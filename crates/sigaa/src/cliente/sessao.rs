//! O que o app pede ao SIGAA. O SIGAA guarda a "turma aberta" na sessão dele: chamadas ao mesmo tempo misturariam
//! dados de turmas. Por isso cada operação espera a anterior e sempre reabre a turma do zero.
use super::http::{AVA, Cliente, PORTAL, Prazos, TURMAS_ANTERIORES, tipo_do_corpo};
use crate::agenda::HoraAula;
use crate::aulas::*;
use crate::documentos::*;
use crate::erro::{Erro, Resultado, TipoErro};
use crate::html::{BASE, decodificar, re};
use crate::portal::*;
use crate::tipos::*;
use crate::turma::*;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, MutexGuard};
use tokio_util::sync::CancellationToken;

/// Semestres que já acabaram quase não mudam.
const VALIDADE_LISTA: Duration = Duration::from_secs(30 * 60);
const MAX_ARQUIVO: usize = 30 * 1024 * 1024;
const MAX_DOCUMENTO: usize = 5 * 1024 * 1024;
const MAX_FOTO: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoDocumento {
    Vinculo,
    Frequencia,
    Comprovante,
}
pub enum Documento {
    Pdf(Vec<u8>),
    /// Página já limpa, para o aparelho imprimir em PDF.
    Html(String),
}
pub struct Arquivo {
    pub corpo: Vec<u8>,
    pub mime: String,
    /// Nome original, do cabeçalho. Quem grava precisa sanear.
    pub nome: Option<String>,
}
pub struct Foto {
    pub corpo: Vec<u8>,
    pub mime: String,
}

struct Interno {
    c: Cliente,
    dados: Option<Dados>,
    lista: Option<(Instant, Vec<TurmaListada>)>,
}

pub struct Sessao {
    i: Mutex<Interno>,
    fim: CancellationToken,
}

/// Falha que vale para a sessão inteira, não só para uma página.
fn acabou(e: &Erro) -> bool {
    matches!(e.tipo, TipoErro::SessaoExpirada | TipoErro::Cancelado)
}

impl Sessao {
    pub async fn entrar(http: Client, usuario: &str, senha: &str) -> Resultado<Self> {
        Self::entrar_em(http, BASE, Prazos::default(), usuario, senha).await
    }
    pub async fn entrar_em(http: Client, base: &str, p: Prazos, usuario: &str, senha: &str) -> Resultado<Self> {
        let fim = CancellationToken::new();
        let mut c = Cliente::novo(http, base, p, fim.clone());
        c.login(usuario, senha).await?;
        Ok(Self { i: Mutex::new(Interno { c, dados: None, lista: None }), fim })
    }

    /// Para tudo o que esta sessão está fazendo. Depois disso, qualquer pedido responde `Cancelado`.
    pub fn encerrar(&self) {
        self.fim.cancel();
    }

    async fn vez(&self) -> Resultado<MutexGuard<'_, Interno>> {
        tokio::select! {
            biased;
            _ = self.fim.cancelled() => Err(Erro::novo(TipoErro::Cancelado, "Sessão encerrada.")),
            g = self.i.lock() => Ok(g),
        }
    }

    /// Portal, notas e turmas encerradas do semestre. Notas e encerradas que falharem ficam de fora.
    pub async fn dados(&self) -> Resultado<Dados> {
        let mut i = self.vez().await?;
        i.lista = None;
        i.buscar_dados().await
    }

    pub async fn semestres(&self) -> Resultado<Semestres> {
        let mut i = self.vez().await?;
        let d = i.base().await?;
        let l = i.listar().await?;
        Ok(agrupar_semestres(&d, &l))
    }

    /// Frequência, notas, aulas e professores de uma turma. O que falhar fica de fora, sem derrubar o resto.
    pub async fn detalhe(&self, turma_id: &str) -> Resultado<DetalheTurma> {
        let mut i = self.vez().await?;
        let mut d = DetalheTurma { turma_id: turma_id.into(), ..Default::default() };
        match i.preencher(&mut d).await {
            Err(e) if acabou(&e) || d.vazio() => Err(e),
            _ => Ok(d),
        }
    }

    /// Seções que o aluno abre na hora. A que falhar volta `None`; se todas falharem, volta o erro.
    pub async fn extras(&self, turma_id: &str, secoes: &[SecaoTurma]) -> Resultado<TurmaExtras> {
        let mut i = self.vez().await?;
        let mut ava = i.abrir(turma_id).await?;
        let mut x = TurmaExtras::default();
        let (mut falha, mut boas) = (None, 0);
        for s in secoes {
            let mut r = i.secao(&ava, *s, &mut x).await;
            if r.as_ref().is_err_and(|e| !acabou(e)) {
                // o SIGAA às vezes perde a turma aberta: reabre uma vez
                ava = i.abrir(turma_id).await?;
                r = i.secao(&ava, *s, &mut x).await;
            }
            match r {
                Ok(()) => boas += 1,
                Err(e) if acabou(&e) => return Err(e),
                Err(e) => falha = Some(e),
            }
        }
        match falha {
            Some(e) if boas == 0 => Err(e),
            _ => Ok(x),
        }
    }

    pub async fn dados_pessoais(&self) -> Resultado<DadosPessoais> {
        let mut i = self.vez().await?;
        let portal = i.c.portal().await?;
        let d = ler_dados_pessoais(&i.c.clicar_em(&portal, "Meus Dados Pessoais", PORTAL).await?)?;
        if d.secoes.is_empty() { Err(Erro::formato()) } else { Ok(d) }
    }

    pub async fn foto(&self, f: &FotoRef) -> Resultado<Foto> {
        let sem = || Erro::nao_encontrado("Foto indisponível.");
        if !foto_valida(&f.id, &f.key) {
            return Err(sem());
        }
        let mut i = self.vez().await?;
        let r = i.c.foto(&f.id, &f.key).await?;
        let mime = tipo_do_corpo(&r);
        if !r.status().is_success() || !["image/jpeg", "image/png", "image/gif", "image/webp"].contains(&mime.as_str())
        {
            return Err(sem());
        }
        Ok(Foto { corpo: i.c.corpo(r, MAX_FOTO).await?, mime })
    }

    pub async fn arquivo(&self, turma_id: &str, id: &str) -> Resultado<Arquivo> {
        if !re!(r"^[A-Za-z0-9]{8,64}$").is_match(id) {
            return Err(Erro::nao_encontrado("Arquivo inválido."));
        }
        let mut i = self.vez().await?;
        let ava = i.abrir(turma_id).await?;
        let r = i.c.baixar(&ava, id).await?;
        let disp = r.headers().get("content-disposition").map(|v| decodificar(v.as_bytes()));
        let nome =
            disp.and_then(|d| re!(r#"(?i)filename\s*=\s*"?([^";]+)"#).captures(&d).map(|c| c[1].trim().to_string()));
        let mime = tipo_do_corpo(&r);
        Ok(Arquivo { corpo: i.c.corpo(r, MAX_ARQUIVO).await?, mime, nome })
    }

    /// Declaração e atestado já saem em PDF do SIGAA; o comprovante é uma página.
    pub async fn documento(&self, tipo: TipoDocumento) -> Resultado<Documento> {
        let mut i = self.vez().await?;
        let portal = i.c.portal().await?;
        let bean = match tipo {
            TipoDocumento::Vinculo => "declaracaoVinculo.emitirDeclaracao",
            TipoDocumento::Frequencia => "atestadoFrequencia.emitirAtestadoFrequencia",
            TipoDocumento::Comprovante => "matriculaGraduacao.verComprovanteSolicitacoes",
        };
        let r = i.c.acao_menu(&portal, bean).await?;
        if r.status().is_server_error() {
            return Err(Erro::fora_do_ar());
        }
        let corpo = i.c.corpo(r, MAX_DOCUMENTO).await?;
        if tipo != TipoDocumento::Comprovante && corpo.starts_with(b"%PDF-") {
            return Ok(Documento::Pdf(corpo));
        }
        let html = decodificar(&corpo);
        if tipo == TipoDocumento::Comprovante && re!(r"(?i)Comprovante de Solicita").is_match(&html) {
            return Ok(Documento::Html(sanitizar_relatorio(&html)?));
        }
        let msg = mensagem_de_erro(&html).unwrap_or_else(|| "Documento indisponível no SIGAA.".into());
        Err(Erro::nao_encontrado(msg))
    }

    /// Hora de cada aula, se o SIGAA tiver o Atestado de Matrícula com a grade. `None`: não tem, ou não bate com as
    /// turmas do aluno.
    pub async fn horas(&self) -> Resultado<Option<Vec<HoraAula>>> {
        let mut i = self.vez().await?;
        let d = i.base().await?;
        let portal = i.c.portal().await?;
        let Some(bean) = re!(r"(?i)#\{\s*([a-z0-9_]+\.[a-z0-9_]*atestadoMatricula[a-z0-9_]*)\s*\}")
            .captures(&portal)
            .map(|c| c[1].to_string())
        else {
            return Ok(None);
        };
        let html = i.c.pagina_do_menu(&portal, &bean).await?;
        crate::horas::ler_horas(&html, &d.turmas)
    }
}

impl Interno {
    async fn buscar_dados(&mut self) -> Resultado<Dados> {
        let portal = self.c.portal().await?;
        let historico = match self.c.pagina_do_menu(&portal, "relatorioNotasAluno.gerarRelatorio").await {
            Ok(h) => ler_notas(&h).unwrap_or_default(),
            Err(e) if acabou(&e) => return Err(e),
            // notas indisponíveis: melhor o histórico de antes do que nenhum
            Err(_) => self.dados.as_ref().map(|d| d.historico.clone()).unwrap_or_default(),
        };
        let mut d = ler_portal(&portal, &historico)?;
        if d.aluno.matricula.is_empty() && d.aluno.semestre.is_empty() {
            return Err(Erro::formato()); // tem o menu, mas nada que se reconheça
        }
        self.dados = Some(d.clone());
        // Matéria que acabou antes das outras some do portal; continua em "Ver turmas anteriores".
        match self.listar().await {
            Ok(l) => {
                d.encerradas =
                    turmas_encerradas(&d.turmas, &l, &d.aluno.semestre).into_iter().map(|x| x.turma).collect();
                if d.turmas.is_empty() && d.encerradas.is_empty() {
                    d.ultimo = agrupar_semestres(&d, &l).semestres.into_iter().find(|s| !s.turmas.is_empty());
                }
            }
            Err(e) if acabou(&e) => return Err(e),
            Err(_) => {}
        }
        self.dados = Some(d.clone());
        Ok(d)
    }

    async fn base(&mut self) -> Resultado<Dados> {
        match &self.dados {
            Some(d) => Ok(d.clone()),
            None => self.buscar_dados().await,
        }
    }

    async fn listar(&mut self) -> Resultado<Vec<TurmaListada>> {
        if self.lista.as_ref().is_none_or(|(q, _)| q.elapsed() > VALIDADE_LISTA) {
            let l = ler_turmas_anteriores(&self.c.turmas_anteriores().await?, &[])?;
            self.lista = Some((Instant::now(), l));
        }
        let l = self.lista.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
        Ok(com_notas(l, self.dados.as_ref().map(|d| d.historico.as_slice()).unwrap_or_default()))
    }

    /// Abre uma turma do próprio aluno: as em andamento pelo portal; as outras por "Ver turmas anteriores".
    async fn abrir(&mut self, id: &str) -> Resultado<String> {
        let sem = || Erro::nao_encontrado("Esta turma mudou de lugar no SIGAA. Volte e abra de novo pela lista.");
        let d = self.base().await?;
        if d.turmas.iter().any(|t| t.id == id) {
            let portal = self.c.portal().await?;
            let onclick = {
                let doc = crate::html::carregar(&portal)?;
                turmas_do_portal(&doc).into_iter().find(|t| t.id == id).and_then(|t| t.onclick.map(str::to_string))
            };
            return self.c.clicar(&portal, &onclick.ok_or_else(sem)?, PORTAL).await;
        }
        let pagina = self.c.turmas_anteriores().await?;
        let onclick =
            ler_turmas_anteriores(&pagina, &[])?.into_iter().find(|x| x.turma.id == id).and_then(|x| x.onclick);
        self.c.clicar(&pagina, &onclick.ok_or_else(sem)?, TURMAS_ANTERIORES).await
    }

    async fn preencher(&mut self, d: &mut DetalheTurma) -> Resultado<()> {
        let ava = self.abrir(&d.turma_id).await?;
        d.andamento = ler_andamento(&ava)?;
        d.topicos = Some(ler_conteudo(&ava)?);
        d.novidades = ler_novidades(&ava)?;
        let freq = self.c.clicar_em(&ava, "Frequência", AVA).await?;
        d.frequencia = ler_frequencia(&freq)?;
        let notas = self.c.clicar_em(&freq, "Ver Notas", AVA).await?;
        d.avaliacoes = ler_avaliacoes(&notas)?;
        let nomes = match self.c.clicar_em(&notas, "Participantes", AVA).await {
            Ok(p) => ler_professores(&p)?,
            Err(e) if acabou(&e) => return Err(e),
            Err(_) => vec![],
        };
        d.professores = if nomes.is_empty() {
            let ava = self.abrir(&d.turma_id).await?;
            ler_professores(&self.c.clicar_em(&ava, "Participantes", AVA).await?)?
        } else {
            nomes
        };
        Ok(())
    }

    async fn secao(&mut self, ava: &str, s: SecaoTurma, x: &mut TurmaExtras) -> Resultado<()> {
        let rotulo = match s {
            SecaoTurma::Participantes => "Participantes",
            SecaoTurma::Plano => "Plano de Ensino",
            SecaoTurma::Avaliacoes => "Avaliações",
            SecaoTurma::Noticias => "Notícias",
            SecaoTurma::Tarefas => "Tarefas",
            SecaoTurma::Programa => "Visualizar Programa",
        };
        let html = self.c.clicar_em(ava, rotulo, AVA).await?;
        match s {
            SecaoTurma::Participantes => x.participantes = Some(ler_participantes(&html)?),
            SecaoTurma::Plano => x.plano = Some(ler_plano(&html)?),
            SecaoTurma::Avaliacoes => x.avaliacoes = Some(ler_datas_avaliacao(&html)?),
            SecaoTurma::Noticias => x.noticias = Some(ler_noticias(&html)?),
            SecaoTurma::Tarefas => x.tarefas = Some(ler_tarefas_turma(&html)?),
            SecaoTurma::Programa => x.programa = Some(ler_programa(&html)?),
        }
        Ok(())
    }
}
