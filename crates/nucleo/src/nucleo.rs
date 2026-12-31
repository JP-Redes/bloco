use crate::avisar::{JaAvisado, entregas, mudancas};
use crate::github::{self, REPO, comparar_versoes};
use crate::{arquivos, disco};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sigaa::agenda::{HoraAula, hora_valida, minutos, sanear};
use sigaa::avisos::ler_avisos;
use sigaa::cliente::{Documento, Foto, Prazos, Sessao, TipoDocumento, cliente_http, sigaa_no_ar};
use sigaa::contrato::*;
use sigaa::erro::{Erro, Resultado, TipoErro};
use sigaa::tipos::*;
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use time::{Date, OffsetDateTime};

/// Onde a senha fica. No Android, cifrada com chave do Keystore.
pub trait Cofre: Send + Sync {
    fn guardar(&self, v: &str) -> Resultado<()>;
    fn ler(&self) -> Resultado<Option<String>>;
    fn apagar(&self) -> Resultado<()>;
}

pub struct Config {
    /// Pasta privada do app.
    pub pasta: PathBuf,
    pub cache: PathBuf,
    pub versao: String,
    pub base: String,
    pub prazos: Prazos,
    /// Só para testes, com servidor local.
    pub permitir_http: bool,
}
impl Config {
    pub fn nova(pasta: PathBuf, cache: PathBuf, versao: &str) -> Self {
        Self {
            pasta,
            cache,
            versao: versao.into(),
            base: sigaa::html::BASE.into(),
            prazos: Prazos::default(),
            permitir_http: false,
        }
    }
}

pub struct Baixado {
    pub caminho: PathBuf,
    pub mime: String,
}
pub enum DocumentoPronto {
    Pdf(Baixado),
    /// Página já limpa, para imprimir.
    Html(String),
}

#[derive(Serialize, Deserialize)]
struct Credencial {
    usuario: String,
    senha: String,
}
#[derive(Serialize, Deserialize)]
struct Conta {
    id: String,
}
/// A cópia local com o dono: a de uma conta nunca é mostrada em outra.
#[derive(Serialize, Deserialize)]
struct Salvo<G> {
    conta: String,
    guardado: G,
}
fn ler_guardado(p: &Path, conta: &str) -> Option<Guardado> {
    match disco::ler::<Salvo<Guardado>>(p) {
        Some(s) => (s.conta == conta).then_some(s.guardado),
        None => disco::ler(p), // a versão 1.0.0 não gravava o dono
    }
}
/// O que o app precisa lembrar sobre o SIGAA e a versão. Nada do aluno.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Memoria {
    no_ar_em: Option<i64>,
    fora_desde: Option<i64>,
    aviso_visto_em: Option<i64>,
    adiada: String,
    adiada_ate: i64,
    novidades_vistas: String,
}

/// Muda ao entrar e ao sair: resposta de uma conta anterior é descartada. É uma só por pasta, porque a verificação com
/// o app fechado usa outro `Nucleo` no mesmo processo. Quem grava dados do aluno segura esta trava.
type Geracao = Arc<Mutex<u64>>;
fn geracao_da_pasta(p: &Path) -> Geracao {
    static TODAS: LazyLock<Mutex<HashMap<PathBuf, Geracao>>> = LazyLock::new(Default::default);
    TODAS.lock().unwrap_or_else(|x| x.into_inner()).entry(p.into()).or_default().clone()
}
fn travar(g: &Geracao) -> MutexGuard<'_, u64> {
    g.lock().unwrap_or_else(|x| x.into_inner())
}

#[derive(Default)]
struct Estado {
    conta: Option<String>,
    sessao: Option<Arc<Sessao>>,
    /// Geração em que esta conta foi aberta.
    geracao: u64,
    /// Quantas vezes o aluno saiu: um login que termina depois disso é descartado.
    saidas: u64,
    guardado: Option<Guardado>,
    situacao: Situacao,
    /// Senhas recusadas há pouco.
    recusas: VecDeque<Instant>,
}

pub struct Nucleo {
    c: Config,
    http: Client,
    gh: Client,
    cofre: Arc<dyn Cofre>,
    /// Trava sempre antes de `e`.
    geracao: Geracao,
    e: Mutex<Estado>,
    /// Um login por vez.
    entrada: tokio::sync::Mutex<()>,
}

const MAX_RECUSAS: usize = 5;
const JANELA_RECUSAS: Duration = Duration::from_secs(15 * 60);
const DIA: i64 = 24 * 3600;

fn agora() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}
/// Nome de arquivo por conta, sem deixar o usuário escrito.
fn id_da_conta(usuario: &str) -> String {
    let h = usuario.trim().to_lowercase();
    format!("{:016x}", h.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}
/// Uma linha com o id e o tipo, e a imagem em seguida. O id muda quando o aluno troca a foto no SIGAA.
fn foto_para_salvar(id: &str, f: &Foto) -> Vec<u8> {
    [format!("{id} {}\n", f.mime).as_bytes(), &f.corpo].concat()
}
fn ler_foto_salva(p: &Path, id: &str) -> Option<Foto> {
    let mut b = std::fs::read(p).ok()?;
    let fim = b.iter().position(|c| *c == b'\n')?;
    let corpo = b.split_off(fim + 1);
    let (de, mime) = std::str::from_utf8(&b[..fim]).ok()?.split_once(' ')?;
    (de == id && mime.starts_with("image/") && !corpo.is_empty()).then(|| Foto { corpo, mime: mime.into() })
}
fn trocou() -> Erro {
    Erro::novo(TipoErro::Cancelado, "Sessão encerrada.")
}

impl Nucleo {
    pub fn novo(c: Config, cofre: Arc<dyn Cofre>) -> Resultado<Self> {
        let geracao = geracao_da_pasta(&c.pasta);
        let e = {
            let g = travar(&geracao);
            let conta = disco::ler::<Conta>(&c.pasta.join("conta.json")).map(|x| x.id);
            let guardado = conta.as_ref().and_then(|x| ler_guardado(&c.pasta.join("guardado.json"), x));
            Estado { conta, guardado, geracao: *g, ..Default::default() }
        };
        arquivos::limpar(&c.cache.join("arquivos"), false);
        Ok(Self {
            http: cliente_http(c.permitir_http)?,
            gh: github::cliente()?,
            c,
            cofre,
            geracao,
            e: Mutex::new(e),
            entrada: Default::default(),
        })
    }

    fn e(&self) -> MutexGuard<'_, Estado> {
        self.e.lock().unwrap_or_else(|x| x.into_inner())
    }
    /// Segura a conta como está, ou recusa se ela mudou. Enquanto isto existir, ninguém entra nem sai.
    fn ainda(&self, geracao: u64) -> Resultado<MutexGuard<'_, u64>> {
        let g = travar(&self.geracao);
        if *g == geracao { Ok(g) } else { Err(trocou()) }
    }
    fn credencial(&self) -> Option<Credencial> {
        serde_json::from_str(&self.cofre.ler().ok()??).ok()
    }
    fn arquivo(&self, nome: &str) -> PathBuf {
        self.c.pasta.join(nome)
    }
    fn memoria(&self) -> Memoria {
        disco::ler(&self.arquivo("memoria.json")).unwrap_or_default()
    }
    fn lembrar(&self, f: impl FnOnce(&mut Memoria)) {
        let mut m = self.memoria();
        f(&mut m);
        let _ = disco::gravar(&self.arquivo("memoria.json"), &m);
    }

    pub fn iniciar(&self) -> Inicio {
        let (conta, guardado) = {
            let e = self.e();
            (e.conta.is_some(), e.guardado.clone())
        };
        Inicio {
            versao: self.c.versao.clone(),
            preferencias: self.preferencias(),
            conta,
            salva: self.credencial().map(|c| c.usuario),
            guardado,
            pessoal: self.pessoal(),
        }
    }

    // ---------------------------------------------------------------- conta

    /// `true`: é outra conta, e o que o aparelho mostrava da anterior precisa sair.
    pub async fn entrar(&self, usuario: &str, senha: &str, salvar: bool) -> Resultado<bool> {
        let usuario = usuario.trim();
        let formato = !usuario.is_empty() && usuario.len() <= 60 && !senha.is_empty() && senha.len() <= 200;
        if !formato || usuario.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(Erro::novo(TipoErro::Credenciais, "Confira o usuário e a senha."));
        }
        let saidas = self.e().saidas;
        let _vez = self.entrada.lock().await;
        self.pode_tentar()?;
        let s = self.abrir_sessao(usuario, senha).await?;
        // a senha primeiro: se o cofre falhar, a conta aberta continua sendo a de antes
        let antes = self.cofre.ler().ok().flatten();
        let c = Credencial { usuario: usuario.into(), senha: senha.into() };
        let cofre = match salvar {
            true => self.cofre.guardar(&serde_json::to_string(&c).unwrap_or_default()),
            false => self.cofre.apagar(),
        };
        if let Err(x) = cofre {
            s.encerrar();
            return Err(x);
        }
        let r = self.assumir(usuario, s, saidas);
        if r.is_err() {
            let _ = match antes {
                Some(v) => self.cofre.guardar(&v),
                None => self.cofre.apagar(),
            };
        }
        r
    }

    /// Entra com a senha salva no aparelho. Responde como `entrar`.
    pub async fn entrar_salva(&self) -> Resultado<bool> {
        let saidas = self.e().saidas;
        let _vez = self.entrada.lock().await;
        let c =
            self.credencial().ok_or_else(|| Erro::novo(TipoErro::Credenciais, "Não há senha salva neste aparelho."))?;
        self.pode_tentar()?;
        let s = self.abrir_com_salva(&c).await?;
        self.assumir(&c.usuario, s, saidas)
    }

    pub fn esquecer_senha(&self) -> Resultado<()> {
        self.cofre.apagar()
    }

    fn pode_tentar(&self) -> Resultado<()> {
        let mut e = self.e();
        if let Some(a) = e.situacao.avisos.iter().find(|a| a.bloqueia_login) {
            return Err(Erro::novo(TipoErro::ForaDoAr, format!("{}. Tente de novo mais tarde.", a.titulo)));
        }
        while e.recusas.front().is_some_and(|t| t.elapsed() > JANELA_RECUSAS) {
            e.recusas.pop_front();
        }
        if e.recusas.len() >= MAX_RECUSAS {
            let m = "Muitas tentativas com senha errada. Espere alguns minutos para não bloquear sua conta.";
            return Err(Erro::novo(TipoErro::Outro, m));
        }
        Ok(())
    }

    async fn abrir_sessao(&self, usuario: &str, senha: &str) -> Resultado<Sessao> {
        let r = Sessao::entrar_em(self.http.clone(), &self.c.base, self.c.prazos, usuario, senha).await;
        match &r {
            Ok(_) => self.e().recusas.clear(),
            Err(x) if x.tipo == TipoErro::Credenciais => self.e().recusas.push_back(Instant::now()),
            Err(_) => {}
        }
        r
    }
    /// Senha salva que o SIGAA recusou é apagada: nunca é reenviada sozinha.
    async fn abrir_com_salva(&self, c: &Credencial) -> Resultado<Sessao> {
        let r = self.abrir_sessao(&c.usuario, &c.senha).await;
        if r.as_ref().is_err_and(|x| x.tipo == TipoErro::Credenciais) {
            let _ = self.cofre.apagar();
            return Err(Erro::novo(TipoErro::Credenciais, "O SIGAA recusou a senha salva. Entre de novo."));
        }
        r
    }

    fn assumir(&self, usuario: &str, s: Sessao, saidas: u64) -> Resultado<bool> {
        let id = id_da_conta(usuario);
        let mut g = travar(&self.geracao);
        let mut e = self.e();
        let outra = e.conta.as_ref() != Some(&id);
        let pode = match (e.saidas == saidas, outra) {
            (false, _) => Err(trocou()),
            (true, true) => disco::gravar(&self.arquivo("conta.json"), &Conta { id: id.clone() }),
            (true, false) => Ok(()),
        };
        if let Err(x) = pode {
            s.encerrar();
            return Err(x);
        }
        if outra {
            self.apagar_leitura(&mut e);
            e.conta = Some(id);
        }
        if let Some(v) = e.sessao.replace(Arc::new(s)) {
            v.encerrar();
        }
        *g += 1;
        e.geracao = *g;
        Ok(outra)
    }
    fn apagar_leitura(&self, e: &mut Estado) {
        e.guardado = None;
        disco::apagar(&self.arquivo("guardado.json"));
        disco::apagar(&self.arquivo("avisado.json"));
        disco::apagar(&self.arquivo("foto.bin"));
        arquivos::limpar(&self.c.cache.join("arquivos"), true);
    }

    /// Para o que está em andamento e apaga a leitura do SIGAA. As marcações do aluno ficam.
    pub fn sair(&self) {
        let mut g = travar(&self.geracao);
        let mut e = self.e();
        *g += 1;
        e.geracao = *g;
        e.saidas += 1;
        if let Some(s) = e.sessao.take() {
            s.encerrar();
        }
        e.conta = None;
        disco::apagar(&self.arquivo("conta.json"));
        self.apagar_leitura(&mut e);
    }

    /// Sessão aberta, ou uma nova com a senha salva. `falhou`: a que o SIGAA acabou de recusar.
    async fn sessao(&self, geracao: u64, falhou: Option<&Arc<Sessao>>) -> Resultado<Arc<Sessao>> {
        let aberta = || -> Resultado<Option<Arc<Sessao>>> {
            let _g = self.ainda(geracao)?;
            let e = self.e();
            if e.conta.is_none() {
                return Err(trocou());
            }
            Ok(e.sessao.clone().filter(|s| falhou.is_none_or(|f| !Arc::ptr_eq(f, s))))
        };
        if let Some(s) = aberta()? {
            return Ok(s);
        }
        let _vez = self.entrada.lock().await;
        // enquanto esperava, outro pedido pode já ter entrado
        if let Some(s) = aberta()? {
            return Ok(s);
        }
        let conta = self.e().conta.clone();
        let c =
            self.credencial().filter(|c| Some(id_da_conta(&c.usuario)) == conta).ok_or_else(Erro::sessao_expirada)?;
        self.pode_tentar()?;
        let s = Arc::new(self.abrir_com_salva(&c).await?);
        let _g = self.ainda(geracao).inspect_err(|_| s.encerrar())?;
        self.e().sessao = Some(s.clone());
        Ok(s)
    }

    /// Roda uma operação no SIGAA. Se a sessão tiver acabado, entra de novo uma única vez.
    async fn no_sigaa<T, F: Future<Output = Resultado<T>>>(&self, f: impl Fn(Arc<Sessao>) -> F) -> Resultado<(u64, T)> {
        let g = self.e().geracao;
        let s = self.sessao(g, None).await?;
        let mut r = f(s.clone()).await;
        if r.as_ref().is_err_and(|x| x.tipo == TipoErro::SessaoExpirada) {
            r = f(self.sessao(g, Some(&s)).await?).await;
        }
        drop(self.ainda(g)?);
        r.map(|v| (g, v))
    }

    // ---------------------------------------------------------------- dados

    /// Muda a cópia local, se a conta ainda for a mesma.
    fn guardar(&self, geracao: u64, f: impl FnOnce(&mut Guardado)) -> Resultado<()> {
        let _g = self.ainda(geracao)?;
        let mut e = self.e();
        let conta = e.conta.clone().ok_or_else(trocou)?;
        let guardado = e.guardado.get_or_insert_default();
        f(guardado);
        // sem espaço no aparelho, por exemplo: o app segue com o que está na memória
        let _ = disco::gravar(&self.arquivo("guardado.json"), &Salvo { conta, guardado });
        Ok(())
    }

    pub async fn dados(&self) -> Resultado<Guardado> {
        let (g, d) = self.no_sigaa(|s| async move { s.dados().await }).await?;
        let t = agora();
        self.lembrar(|m| (m.no_ar_em, m.fora_desde) = (Some(t), None));
        self.guardar(g, |x| {
            if d.aluno.foto.is_none() {
                disco::apagar(&self.arquivo("foto.bin")); // o aluno tirou a foto do SIGAA
            }
            if x.dados.aluno.semestre != d.aluno.semestre {
                (x.detalhes, x.horas, x.horas_de) = Default::default();
            }
            x.detalhes.retain(|y| d.todas().any(|t| t.id == y.turma_id));
            x.dados = d;
            x.atualizado_em = t;
        })?;
        self.e().guardado.clone().ok_or_else(trocou)
    }

    pub async fn detalhe(&self, turma: &str) -> Resultado<DetalheTurma> {
        let id = turma.to_string();
        let (g, d) = self
            .no_sigaa(move |s| {
                let id = id.clone();
                async move { s.detalhe(&id).await }
            })
            .await?;
        let nova = d.clone();
        self.guardar(g, |x| {
            if x.dados.todas().any(|t| t.id == nova.turma_id) {
                x.detalhes.retain(|y| y.turma_id != nova.turma_id);
                x.detalhes.push(nova);
            }
        })?;
        Ok(d)
    }

    /// Hora das aulas pelo SIGAA: tenta uma vez por semestre. Vazio: o SIGAA não mostra.
    pub async fn horas(&self) -> Resultado<Vec<HoraAula>> {
        let g = self.e().guardado.clone().unwrap_or_default();
        if !g.horas_de.is_empty() && g.horas_de == g.dados.aluno.semestre {
            return Ok(g.horas);
        }
        if g.dados.turmas.is_empty() {
            return Ok(vec![]); // sem matrícula o atestado não existe; tenta de novo quando houver turmas
        }
        let (n, h) = self.no_sigaa(|s| async move { s.horas().await }).await?;
        let h = h.unwrap_or_default();
        self.guardar(n, |x| (x.horas, x.horas_de) = (h.clone(), x.dados.aluno.semestre.clone()))?;
        Ok(h)
    }

    pub async fn semestres(&self) -> Resultado<Semestres> {
        Ok(self.no_sigaa(|s| async move { s.semestres().await }).await?.1)
    }
    pub async fn extras(&self, turma: &str, secoes: Vec<SecaoTurma>) -> Resultado<TurmaExtras> {
        let t = turma.to_string();
        let r = self.no_sigaa(move |s| {
            let (t, x) = (t.clone(), secoes.clone());
            async move { s.extras(&t, &x).await }
        });
        Ok(r.await?.1)
    }
    pub async fn dados_pessoais(&self) -> Resultado<DadosPessoais> {
        Ok(self.no_sigaa(|s| async move { s.dados_pessoais().await }).await?.1)
    }
    /// A foto do próprio aluno fica no aparelho até sair da conta; as de colegas, nunca.
    pub async fn foto(&self, f: FotoRef) -> Resultado<Foto> {
        if self.foto_do_aluno(&self.e(), &f.id)
            && let Some(x) = ler_foto_salva(&self.arquivo("foto.bin"), &f.id)
        {
            return Ok(x);
        }
        let id = f.id.clone();
        let (g, x) = self
            .no_sigaa(move |s| {
                let f = f.clone();
                async move { s.foto(&f).await }
            })
            .await?;
        // com a trava: sair apaga o arquivo, e uma resposta atrasada não pode recriá-lo
        let _g = self.ainda(g)?;
        let e = self.e();
        if self.foto_do_aluno(&e, &id) {
            // sem espaço no aparelho: busca de novo na próxima vez
            let _ = disco::gravar_bytes(&self.arquivo("foto.bin"), &foto_para_salvar(&id, &x));
        }
        Ok(x)
    }
    fn foto_do_aluno(&self, e: &Estado, id: &str) -> bool {
        e.guardado.as_ref().and_then(|g| g.dados.aluno.foto.as_ref()).is_some_and(|f| f.id == id)
    }

    // ---------------------------------------------------------------- arquivos

    fn gravar_arquivo(&self, geracao: u64, nome: &str, corpo: &[u8]) -> Resultado<PathBuf> {
        let falha = |_| Erro::novo(TipoErro::Outro, "Não foi possível salvar no aparelho. Confira o espaço livre.");
        let unico = OffsetDateTime::now_utc().unix_timestamp_nanos();
        let pasta = self.c.cache.join("arquivos").join(unico.to_string());
        // com a trava: sair apaga a pasta, e um download atrasado não pode recriá-la
        let _g = self.ainda(geracao)?;
        std::fs::create_dir_all(&pasta).map_err(falha)?;
        let p = pasta.join(nome);
        std::fs::write(&p, corpo).map_err(falha)?;
        Ok(p)
    }

    pub async fn baixar(&self, turma: &str, id: &str, titulo: &str) -> Resultado<Baixado> {
        let (t, i) = (turma.to_string(), id.to_string());
        let (g, a) = self
            .no_sigaa(move |s| {
                let (t, i) = (t.clone(), i.clone());
                async move { s.arquivo(&t, &i).await }
            })
            .await?;
        let (nome, mime) = arquivos::nome_e_tipo(titulo, a.nome.as_deref(), &a.mime);
        Ok(Baixado { caminho: self.gravar_arquivo(g, &nome, &a.corpo)?, mime })
    }

    pub async fn documento(&self, tipo: TipoDocumento) -> Resultado<DocumentoPronto> {
        let (g, d) = self.no_sigaa(move |s| async move { s.documento(tipo).await }).await?;
        Ok(match d {
            Documento::Html(h) => DocumentoPronto::Html(h),
            Documento::Pdf(b) => {
                let nome = if tipo == TipoDocumento::Vinculo {
                    "Declaração de vínculo.pdf"
                } else {
                    "Atestado de frequência.pdf"
                };
                DocumentoPronto::Pdf(Baixado {
                    caminho: self.gravar_arquivo(g, nome, &b)?,
                    mime: "application/pdf".into(),
                })
            }
        })
    }

    // ---------------------------------------------------------------- do aluno

    fn arquivo_pessoal(&self) -> Option<PathBuf> {
        self.e().conta.as_ref().map(|c| self.arquivo(&format!("pessoal-{c}.json")))
    }
    pub fn pessoal(&self) -> Pessoal {
        self.arquivo_pessoal().and_then(|p| disco::ler(&p)).unwrap_or_default()
    }
    pub fn gravar_pessoal(&self, mut p: Pessoal) -> Resultado<()> {
        p.marcacoes = sanear(p.marcacoes);
        p.horas.retain(|h| hora_valida(&h.inicio) && hora_valida(&h.fim) && minutos(&h.inicio) < minutos(&h.fim));
        disco::gravar(&self.arquivo_pessoal().ok_or_else(trocou)?, &p)
    }
    pub fn preferencias(&self) -> Preferencias {
        disco::ler(&self.arquivo("preferencias.json")).unwrap_or_default()
    }
    pub fn gravar_preferencias(&self, p: &Preferencias) -> Resultado<()> {
        if p.segundo_plano() && self.credencial().is_none() {
            let m = "Este aviso consulta o SIGAA com o app fechado. Saia e entre de novo com \"Salvar senha\" ligado.";
            return Err(Erro::novo(TipoErro::Outro, m));
        }
        disco::gravar(&self.arquivo("preferencias.json"), p)
    }
    /// Entregas a agendar no aparelho. Vazio se o aviso estiver desligado ou não houver conta aberta.
    pub fn lembretes(&self, hoje: Date, minuto: u16) -> Vec<Lembrete> {
        let g = self.e().guardado.clone();
        match g.filter(|_| self.preferencias().avisar_entregas) {
            Some(g) => entregas(&g, &self.pessoal(), hoje, minuto),
            None => vec![],
        }
    }

    /// Verificação com o app fechado: lê de novo e diz o que mudou. Se o aluno sair ou trocar de conta no meio, não
    /// grava nem avisa nada.
    pub async fn verificar(&self, prazo: Duration) -> Resultado<Vec<Lembrete>> {
        let fim = tokio::time::Instant::now() + prazo;
        let demorou = |_| Erro::novo(TipoErro::Demorou, "A verificação demorou demais.");
        let pref = self.preferencias();
        let (geracao, antes) = {
            let e = self.e();
            (e.geracao, e.guardado.clone())
        };
        let Some(antes) = antes.filter(|_| pref.segundo_plano()) else { return Ok(vec![]) };
        let mut novo = tokio::time::timeout_at(fim, self.dados()).await.map_err(demorou)??;
        if pref.avisar_faltas {
            for t in novo.dados.turmas.clone() {
                match tokio::time::timeout_at(fim, self.detalhe(&t.id)).await {
                    Ok(Err(e)) if e.tipo == TipoErro::Cancelado => return Err(e),
                    // para aqui, mas segue com o que já leu: a sala nova já foi gravada e não seria avisada depois
                    Err(_) => break,
                    Ok(Err(e)) if matches!(e.tipo, TipoErro::SessaoExpirada | TipoErro::Credenciais) => break,
                    Ok(_) => {}
                }
            }
            novo = self.e().guardado.clone().ok_or_else(trocou)?;
        }
        let _g = self.ainda(geracao)?;
        let p = self.arquivo("avisado.json");
        let mut ja: JaAvisado = disco::ler(&p).unwrap_or_default();
        let v = mudancas(&antes, &novo, &pref, &mut ja);
        disco::gravar(&p, &ja)?;
        Ok(v)
    }

    // ---------------------------------------------------------------- situação e versão

    /// O SIGAA está no ar? Há manutenção anunciada?
    pub async fn situacao(&self) -> Situacao {
        let t = agora();
        let url = format!("https://raw.githubusercontent.com/{REPO}/main/avisos.json");
        let avisos = github::texto(&self.gh, &url);
        let (no_ar, json) = tokio::join!(sigaa_no_ar(&self.http, &self.c.base), avisos);
        // sem conectar no SIGAA, mas com o GitHub respondendo: a internet funciona, o SIGAA é que está fora
        let estado = match (&no_ar, &json) {
            (Ok(true), _) => EstadoSigaa::NoAr,
            (Ok(false), _) | (Err(_), Some(_)) => EstadoSigaa::Fora,
            (Err(_), None) => EstadoSigaa::SemInternet,
        };
        self.lembrar(|m| {
            match estado {
                EstadoSigaa::NoAr => (m.no_ar_em, m.fora_desde) = (Some(t), None),
                EstadoSigaa::Fora => m.fora_desde = m.fora_desde.or(Some(t)),
                _ => {}
            }
            if json.as_ref().is_some_and(|j| ler_avisos(j, OffsetDateTime::now_utc(), None, None).is_empty()) {
                m.aviso_visto_em = None;
            } else if json.is_some() {
                m.aviso_visto_em = m.aviso_visto_em.or(Some(t));
            }
        });
        let m = self.memoria();
        let quando = |x: Option<i64>| x.and_then(|x| OffsetDateTime::from_unix_timestamp(x).ok());
        let s = Situacao {
            sigaa: estado,
            desde: m.fora_desde.filter(|_| estado == EstadoSigaa::Fora),
            avisos: match json {
                Some(j) => ler_avisos(&j, OffsetDateTime::now_utc(), quando(m.no_ar_em), quando(m.aviso_visto_em)),
                None => self.e().situacao.avisos.clone(),
            },
        };
        self.e().situacao = s.clone();
        s
    }

    /// Versão mais nova, se houver. `forcar`: ignora o "Agora não".
    pub async fn atualizacao(&self, forcar: bool) -> Resultado<Option<Atualizacao>> {
        let url = format!("https://github.com/{REPO}/releases/latest/download/versao.json");
        let a = github::texto(&self.gh, &url).await.and_then(|j| github::ler_versao(&j));
        let a =
            a.ok_or_else(|| Erro::novo(TipoErro::SemInternet, "Não deu para verificar agora. Confira a internet."))?;
        let m = self.memoria();
        let adiada = !forcar && m.adiada == a.versao && agora() < m.adiada_ate;
        Ok((comparar_versoes(&a.versao, &self.c.versao).is_gt() && !adiada).then_some(a))
    }
    pub fn adiar(&self, versao: &str) {
        self.lembrar(|m| (m.adiada, m.adiada_ate) = (versao.into(), agora() + DIA));
    }
    /// O que mudou nesta versão. `so_novas`: vazio se o aluno já viu.
    pub async fn novidades(&self, so_novas: bool) -> Resultado<Vec<String>> {
        if so_novas && self.memoria().novidades_vistas == self.c.versao {
            return Ok(vec![]);
        }
        let url = format!("https://github.com/{REPO}/releases/download/v{}/versao.json", self.c.versao);
        let a = github::texto(&self.gh, &url).await.and_then(|j| github::ler_versao(&j));
        a.map(|a| a.notas)
            .ok_or_else(|| Erro::novo(TipoErro::SemInternet, "Não deu para carregar agora. Confira a internet."))
    }
    pub fn novidades_vistas(&self) {
        self.lembrar(|m| m.novidades_vistas = self.c.versao.clone());
    }
}
