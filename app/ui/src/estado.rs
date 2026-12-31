//! Estado do app e o que muda nele. As telas só leem daqui e chamam estas funções.
use crate::rotas::Rota;
use crate::telas::{Andamento, Passo};
use crate::{demo, ponte, util};
use leptos::prelude::*;
use leptos::task::spawn_local;
use sigaa::agenda::{HoraAula, Marcacao};
use sigaa::contrato::*;
use sigaa::erro::{Erro, TipoErro};
use sigaa::tipos::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use time::Date;

#[derive(Debug, Clone, PartialEq)]
pub enum Folha {
    Login,
    Semestre,
    Versao(Atualizacao),
    Novidades(Vec<String>),
    Apagar(Marcacao),
    Visor {
        titulo: String,
        aberto: Aberto,
    },
    /// Material na demonstração, que não tem arquivo de verdade.
    Exemplo(ItemTopico),
    Horas,
}

#[derive(Clone, Copy)]
pub struct App {
    pub rota: RwSignal<Rota>,
    pub folha: RwSignal<Option<Folha>>,
    pub toast: RwSignal<String>,
    toast_n: StoredValue<u32>,
    pub demo: RwSignal<bool>,
    /// "Testar situações", só na demonstração.
    pub demo_fora: RwSignal<bool>,
    pub demo_fim: RwSignal<bool>,
    pub versao: RwSignal<String>,
    pub preferencias: RwSignal<Preferencias>,
    pub salva: RwSignal<Option<String>>,
    pub guardado: RwSignal<Option<Guardado>>,
    pub pessoal: RwSignal<Pessoal>,
    pub situacao: RwSignal<Situacao>,
    pub agora: RwSignal<(Date, u16)>,
    pub carregando: RwSignal<bool>,
    /// Primeira carga em andamento: a tela de preparo cobre o app até tudo chegar.
    pub preparo: RwSignal<Option<Andamento>>,
    /// Já há o que mostrar, mas o resto está demorando.
    pub preparo_demora: RwSignal<bool>,
    /// Mensagem quando a primeira carga falha e não há nada para mostrar.
    pub erro: RwSignal<Option<Erro>>,
    /// Turmas sendo abertas, e o erro das que falharam.
    pub abrindo: RwSignal<BTreeSet<String>>,
    pub falhas: RwSignal<BTreeMap<String, String>>,
    /// Detalhes de semestres anteriores: só na memória.
    antigos: RwSignal<BTreeMap<String, DetalheTurma>>,
    pub semestres: RwSignal<Option<Semestres>>,
    /// Semestre escolhido em Matérias. Vazio: o do momento.
    pub semestre: RwSignal<String>,
    pub extras: RwSignal<HashMap<(String, SecaoTurma), Result<TurmaExtras, String>>>,
    extras_indo: RwSignal<Vec<(String, SecaoTurma)>>,
    pub pessoais: RwSignal<Option<Result<DadosPessoais, String>>>,
    fotos: RwSignal<HashMap<FotoRef, Option<String>>>,
    pub dia: RwSignal<Date>,
    /// Calendário por mês ou por semana. `None`: o aluno não escolheu.
    pub ver_mes: RwSignal<Option<bool>>,
    pub simuladas: RwSignal<HashMap<String, BTreeSet<usize>>>,
    pub provas: RwSignal<HashMap<String, f64>>,
    pub ocupado: RwSignal<Option<String>>,
    /// Muda ao entrar, sair e atualizar: resposta atrasada é descartada.
    vez: StoredValue<u32>,
    versao_vista_em: StoredValue<i64>,
}

pub fn app() -> App {
    expect_context()
}
fn janela() -> web_sys::Window {
    web_sys::window().expect("janela")
}

impl App {
    pub fn novo() -> Self {
        let agora = util::agora();
        Self {
            rota: RwSignal::new(Rota::Inicio),
            folha: RwSignal::new(None),
            toast: Default::default(),
            toast_n: StoredValue::new(0),
            demo: RwSignal::new(false),
            demo_fora: RwSignal::new(false),
            demo_fim: RwSignal::new(false),
            versao: RwSignal::new(env!("CARGO_PKG_VERSION").into()),
            preferencias: Default::default(),
            salva: Default::default(),
            guardado: RwSignal::new(None),
            pessoal: Default::default(),
            situacao: Default::default(),
            agora: RwSignal::new(agora),
            carregando: RwSignal::new(false),
            preparo: RwSignal::new(None),
            preparo_demora: RwSignal::new(false),
            erro: RwSignal::new(None),
            abrindo: Default::default(),
            falhas: Default::default(),
            antigos: Default::default(),
            semestres: RwSignal::new(None),
            semestre: Default::default(),
            extras: Default::default(),
            extras_indo: Default::default(),
            pessoais: RwSignal::new(None),
            fotos: Default::default(),
            dia: RwSignal::new(agora.0),
            ver_mes: RwSignal::new(None),
            simuladas: Default::default(),
            provas: Default::default(),
            ocupado: Default::default(),
            vez: StoredValue::new(0),
            versao_vista_em: StoredValue::new(0),
        }
    }

    // ------------------------------------------------------------ navegação

    fn historico(&self, r: &Rota, troca: bool) {
        let url = format!("#{}", r.texto());
        if let Ok(h) = janela().history() {
            // cada passo guarda quantos há antes dele: é assim que `voltar` sabe se ainda há para onde ir
            let antes = h.state().ok().and_then(|s| s.as_f64()).unwrap_or(0.0);
            let _ = if troca {
                h.replace_state_with_url(&antes.into(), "", Some(&url))
            } else {
                h.push_state_with_url(&(antes + 1.0).into(), "", Some(&url))
            };
        }
    }
    /// O botão voltar do Android pergunta aqui. Falso: não há passo anterior, e o app sai.
    pub fn voltar(&self) -> bool {
        // depois de sair da conta sobram passos antigos, que não levam a lugar nenhum
        if self.rota.get_untracked() == Rota::Inicio && self.folha.get_untracked().is_none() {
            return false;
        }
        let Ok(h) = janela().history() else { return false };
        h.state().ok().and_then(|s| s.as_f64()).unwrap_or(0.0) > 0.0 && h.back().is_ok()
    }
    pub fn ir(&self, r: Rota) {
        if self.rota.get_untracked() == r {
            return;
        }
        // trocar de aba dentro da matéria não enche o histórico: voltar sai da matéria
        let mesma = matches!((&self.rota.get_untracked(), &r), (Rota::Materia(a, _), Rota::Materia(b, _)) if a == b);
        self.historico(&r, mesma);
        self.folha.set(None);
        self.rota.set(r);
    }
    /// Troca a tela sem deixar a anterior no histórico (entrar e sair da conta).
    pub fn trocar(&self, r: Rota) {
        self.historico(&r, true);
        self.folha.set(None);
        self.rota.set(r);
    }
    /// A folha conta como um passo: o botão voltar a fecha.
    pub fn abrir_folha(&self, f: Folha) {
        if self.folha.get_untracked().is_none() {
            self.historico(&self.rota.get_untracked(), false);
        }
        self.folha.set(Some(f));
    }
    pub fn fechar_folha(&self) {
        if self.folha.get_untracked().is_some() {
            let _ = janela().history().map(|h| h.back());
        }
    }
    /// Botão voltar do Android ou do navegador.
    pub fn voltou(&self) {
        if self.folha.get_untracked().is_some() {
            self.folha.set(None);
            return;
        }
        let r = Rota::ler(&janela().location().hash().unwrap_or_default());
        // com a conta aberta, voltar não cai na tela de entrada
        let conta = self.guardado.with_untracked(|g| g.is_some())
            || self.carregando.get_untracked()
            || self.erro.with_untracked(|e| e.is_some());
        let r = match (conta, r) {
            (true, Rota::Inicio) => Rota::Hoje,
            (false, _) => Rota::Inicio,
            (_, r) => r,
        };
        self.rota.set(r);
    }
    pub fn avisar(&self, m: impl Into<String>) {
        let n = self.toast_n.get_value() + 1;
        self.toast_n.set_value(n);
        self.toast.set(m.into());
        let s = *self;
        set_timeout(
            move || {
                if s.toast_n.get_value() == n {
                    s.toast.set(String::new());
                }
            },
            std::time::Duration::from_millis(3200),
        );
    }

    // ------------------------------------------------------------ início e conta

    pub fn iniciar(&self) {
        let s = *self;
        self.historico(&Rota::Inicio, true);
        if !ponte::nativo() {
            return;
        }
        spawn_local(async move {
            s.abrir_conta().await;
            s.ver_situacao();
            if let Ok(n) = ponte::novidades(true).await
                && !n.is_empty()
                && s.folha.get_untracked().is_none()
            {
                s.abrir_folha(Folha::Novidades(n));
            }
            s.ver_versao();
        });
    }
    /// Mostra a conta que está aberta no aparelho, se houver. Se o aluno entrou na demonstração ou saiu enquanto a
    /// resposta não vinha, ela não toma o lugar do que ele escolheu.
    async fn abrir_conta(self) {
        let vez = self.vez.get_value();
        let Ok(i) = ponte::iniciar().await else { return };
        self.versao.set(i.versao);
        self.preferencias.set(i.preferencias);
        self.salva.set(i.salva);
        if !self.vale(vez) {
            return;
        }
        self.pessoal.set(i.pessoal);
        if i.conta {
            self.guardado.set(i.guardado);
            self.trocar(Rota::Hoje);
            self.atualizar(false);
        }
    }
    /// Quando o app volta para a frente.
    pub fn voltou_ao_app(&self) {
        self.agora.set(if self.demo.get_untracked() { demo::agora() } else { util::agora() });
        if ponte::nativo() && !self.demo.get_untracked() {
            self.ver_situacao();
            self.ver_versao();
        }
    }

    fn nova_vez(&self) -> u32 {
        let n = self.vez.get_value() + 1;
        self.vez.set_value(n);
        self.abrindo.set(Default::default());
        self.extras_indo.set(vec![]);
        n
    }
    fn vale(&self, vez: u32) -> bool {
        self.vez.get_value() == vez
    }
    fn limpar(&self) {
        self.nova_vez();
        self.guardado.set(None);
        self.erro.set(None);
        self.carregando.set(false);
        self.preparo.set(None);
        self.falhas.set(Default::default());
        self.antigos.set(Default::default());
        self.semestres.set(None);
        self.semestre.set(String::new());
        self.ver_mes.set(None);
        self.extras.set(Default::default());
        self.pessoais.set(None);
        self.fotos.set(Default::default());
        self.simuladas.set(Default::default());
        self.provas.set(Default::default());
        self.ocupado.set(None);
    }

    pub fn entrar_demo(&self) {
        self.limpar();
        self.demo.set(true);
        self.demo_fora.set(false);
        self.demo_fim.set(false);
        self.agora.set(demo::agora());
        self.dia.set(demo::agora().0);
        self.pessoal.set(demo::pessoal());
        self.guardado.set(Some(demo::guardado(false)));
        self.semestres.set(Some(demo::demo().semestres.clone()));
        self.trocar(Rota::Hoje);
    }
    pub fn demo_situacao(&self) {
        let (fora, fim) = (self.demo_fora.get_untracked(), self.demo_fim.get_untracked());
        self.guardado.set(Some(demo::guardado(fim)));
        self.situacao.set(Situacao {
            sigaa: if fora { EstadoSigaa::Fora } else { EstadoSigaa::NoAr },
            desde: None,
            avisos: if fora {
                vec![AvisoMural {
                    titulo: "O SIGAA não está respondendo".into(),
                    texto: "Exemplo de aviso de manutenção.".into(),
                    previsao: Some("hoje, 22h".into()),
                    ativo: true,
                    ..Default::default()
                }]
            } else {
                vec![]
            },
        });
    }

    /// Mostra a tela do primeiro acesso, sem buscar nada.
    pub fn demo_preparo(&self) {
        let (s, vez) = (*self, self.nova_vez());
        let total = demo::demo().dados.todas().count();
        let passos = [(Passo::Materias, 0), (Passo::Foto, 0)]
            .into_iter()
            .chain((0..=total).map(|n| (Passo::Turmas, n)))
            .chain([(Passo::Horas, total)])
            .map(|(passo, abertas)| Some(Andamento { passo, abertas, total }))
            .chain([None]);
        self.preparo_demora.set(false);
        for (i, p) in passos.enumerate() {
            let mudar = move || {
                if s.vale(vez) {
                    s.preparo.set(p);
                    if p.is_none() {
                        s.trocar(Rota::Hoje);
                    }
                }
            };
            set_timeout(mudar, std::time::Duration::from_millis(600 * i as u64));
        }
    }

    /// Depois do login aceito.
    pub fn entrou(&self) {
        let s = *self;
        self.limpar();
        self.demo.set(false);
        self.agora.set(util::agora());
        self.dia.set(util::agora().0);
        // outra conta pode ter marcações próprias; a mesma conta reaproveita a cópia local
        spawn_local(s.abrir_conta());
    }
    pub fn sair(&self) {
        let s = *self;
        let era_demo = self.demo.get_untracked();
        self.limpar();
        self.demo.set(false);
        self.situacao.set(Default::default());
        self.pessoal.set(Default::default());
        self.trocar(Rota::Inicio);
        if ponte::nativo() {
            spawn_local(async move {
                if era_demo {
                    // a demonstração pode ter sido aberta por cima de uma conta: ela volta, em vez de parecer encerrada
                    s.abrir_conta().await;
                } else if let Err(e) = ponte::sair().await {
                    s.avisar(e.mensagem);
                }
                s.ver_situacao();
            });
        }
    }

    // ------------------------------------------------------------ dados

    /// Decide o que fazer com uma falha. Devolve o texto para mostrar no lugar do conteúdo.
    fn falhou(&self, e: &Erro) -> String {
        match e.tipo {
            TipoErro::SessaoExpirada | TipoErro::Credenciais => {
                if self.folha.get_untracked().is_none() {
                    if e.tipo == TipoErro::Credenciais {
                        self.salva.set(None); // recusada: já foi apagada do aparelho. Na sessão expirada ela continua lá
                    }
                    self.avisar(e.mensagem.clone());
                    self.abrir_folha(Folha::Login);
                }
            }
            TipoErro::ForaDoAr | TipoErro::Demorou | TipoErro::SemInternet => self.ver_situacao(),
            _ => {}
        }
        e.mensagem.clone()
    }

    pub fn atualizar(&self, pedido: bool) {
        let s = *self;
        if self.demo.get_untracked() {
            let fora = self.demo_fora.get_untracked();
            return self.avisar(if fora {
                "Não deu para atualizar agora: SIGAA fora do ar."
            } else {
                "Dados atualizados"
            });
        }
        if self.carregando.get_untracked() {
            return;
        }
        let vez = self.nova_vez();
        self.carregando.set(true);
        self.erro.set(None);
        // sem matéria nenhuma aberta, as telas mudariam a cada resposta: espera tudo chegar
        let vazio = self
            .guardado
            .with_untracked(|g| g.as_ref().is_none_or(|g| g.detalhes.is_empty() && g.dados.todas().next().is_some()));
        self.preparo.set(vazio.then_some(Andamento::INICIO));
        self.preparo_demora.set(false);
        spawn_local(async move {
            let r = ponte::dados().await;
            if !s.vale(vez) {
                return;
            }
            s.carregando.set(false);
            let g = match r {
                Ok(g) => g,
                Err(e) => {
                    s.preparo.set(None);
                    let m = s.falhou(&e);
                    if s.guardado.get_untracked().is_none() {
                        s.erro.set(Some(e));
                    } else if s.folha.get_untracked().is_none() {
                        s.avisar(format!("Não deu para atualizar agora. {m}"));
                    }
                    return;
                }
            };
            let turmas: Vec<String> = g.dados.todas().map(|t| t.id.clone()).collect();
            let tem_aulas = !g.dados.turmas.is_empty();
            let foto = g.dados.aluno.foto.clone();
            s.guardado.set(Some(g));
            s.extras.set(Default::default());
            s.antigos.set(Default::default());
            s.falhas.set(Default::default());
            if pedido {
                s.avisar("Dados atualizados");
            }
            s.abrindo.set(turmas.iter().cloned().collect());
            let andar = |passo, abertas| {
                let total = turmas.len();
                s.preparo.update(|p| {
                    if let Some(p) = p {
                        *p = Andamento { passo, abertas, total };
                    }
                });
            };
            if s.preparo.with_untracked(|p| p.is_some()) {
                let demorou = move || {
                    if s.vale(vez) {
                        s.preparo_demora.set(true);
                    }
                };
                set_timeout(demorou, std::time::Duration::from_secs(20));
                andar(Passo::Foto, 0);
                if let Some(f) = foto {
                    let r = ponte::foto(&f).await;
                    if !s.vale(vez) {
                        return;
                    }
                    // se falhar, a tela tenta de novo quando for mostrar
                    if let Ok(x) = r {
                        s.fotos.update(|m| drop(m.insert(f, Some(x))));
                    }
                }
            }
            for (i, id) in turmas.iter().enumerate() {
                andar(Passo::Turmas, i);
                s.abrir_turma(id.clone(), vez).await;
                if !s.vale(vez) {
                    return;
                }
            }
            andar(Passo::Horas, turmas.len());
            if tem_aulas
                && let Ok(h) = ponte::horas().await
                && s.vale(vez)
            {
                s.guardado.update(|g| {
                    if let Some(g) = g {
                        g.horas = h;
                    }
                });
            }
            if s.vale(vez) {
                s.preparo.set(None);
            }
        });
    }

    async fn abrir_turma(&self, id: String, vez: u32) {
        let r = ponte::detalhe(&id).await;
        if !self.vale(vez) {
            return;
        }
        match r {
            Ok(d) => {
                self.falhas.update(|f| drop(f.remove(&id)));
                let do_momento =
                    self.guardado.with_untracked(|g| g.as_ref().is_some_and(|g| g.dados.todas().any(|t| t.id == id)));
                if do_momento {
                    self.guardado.update(|g| {
                        if let Some(g) = g {
                            g.detalhes.retain(|x| x.turma_id != id);
                            g.detalhes.push(d);
                        }
                    });
                } else {
                    self.antigos.update(|a| drop(a.insert(id.clone(), d)));
                }
            }
            Err(e) => {
                let m = self.falhou(&e);
                self.falhas.update(|f| drop(f.insert(id.clone(), m)));
            }
        }
        self.abrindo.update(|a| {
            a.remove(&id);
        });
    }
    /// Turma de semestre anterior (ou que falhou): busca quando o aluno abre.
    pub fn pedir_turma(&self, id: &str) {
        let tem = self.detalhe_untracked(id).is_some() || self.abrindo.with_untracked(|a| a.contains(id));
        if self.demo.get_untracked() || tem || self.falhas.with_untracked(|f| f.contains_key(id)) {
            return;
        }
        self.tentar_turma(id);
    }
    pub fn tentar_turma(&self, id: &str) {
        let (s, id, vez) = (*self, id.to_string(), self.vez.get_value());
        self.falhas.update(|f| drop(f.remove(&id)));
        self.abrindo.update(|a| {
            a.insert(id.clone());
        });
        spawn_local(async move { s.abrir_turma(id, vez).await });
    }

    pub fn detalhe(&self, id: &str) -> Option<DetalheTurma> {
        self.guardado
            .with(|g| g.as_ref()?.detalhes.iter().find(|d| d.turma_id == id).cloned())
            .or_else(|| self.antigos.with(|a| a.get(id).cloned()))
    }
    fn detalhe_untracked(&self, id: &str) -> Option<DetalheTurma> {
        untrack(|| self.detalhe(id))
    }
    pub fn turma(&self, id: &str) -> Option<Turma> {
        self.guardado.with(|g| g.as_ref()?.dados.todas().find(|t| t.id == id).cloned()).or_else(|| {
            self.semestres.with(|s| s.as_ref()?.semestres.iter().flat_map(|x| &x.turmas).find(|t| t.id == id).cloned())
        })
    }
    /// Semestre mostrado quando nenhum foi escolhido.
    pub fn semestre_do_momento(&self) -> String {
        self.guardado.with(|g| {
            let Some(g) = g else { return String::new() };
            g.dados.ultimo.as_ref().map_or_else(|| g.dados.aluno.semestre.clone(), |u| u.semestre.clone())
        })
    }
    pub fn semestre_visto(&self) -> String {
        let s = self.semestre.get();
        if s.is_empty() { self.semestre_do_momento() } else { s }
    }
    pub fn pedir_semestres(&self) {
        let s = *self;
        if self.semestres.with_untracked(|x| x.is_some()) || self.demo.get_untracked() {
            return;
        }
        let vez = self.vez.get_value();
        spawn_local(async move {
            let r = ponte::semestres().await;
            if !s.vale(vez) {
                return;
            }
            match r {
                Ok(x) => s.semestres.set(Some(x)),
                Err(e) => {
                    s.fechar_folha();
                    s.avisar(s.falhou(&e));
                }
            }
        });
    }

    pub fn pedir_extra(&self, turma: &str, secao: SecaoTurma) {
        let k = (turma.to_string(), secao);
        let pronto = self.extras.with_untracked(|x| x.get(&k).is_some_and(|r| r.is_ok()));
        if pronto || self.extras_indo.with_untracked(|v| v.contains(&k)) {
            return;
        }
        if self.demo.get_untracked() {
            let x = if turma == demo::TURMA_COM_EXTRAS { demo::demo().extras.clone() } else { TurmaExtras::default() };
            return self.extras.update(|e| drop(e.insert(k, Ok(x))));
        }
        let (s, vez) = (*self, self.vez.get_value());
        self.extras.update(|e| drop(e.remove(&k)));
        self.extras_indo.update(|v| v.push(k.clone()));
        spawn_local(async move {
            let r = ponte::extras(&k.0, &[k.1]).await;
            if !s.vale(vez) {
                return;
            }
            s.extras_indo.update(|v| v.retain(|x| *x != k));
            let r = r.map_err(|e| s.falhou(&e));
            s.extras.update(|e| drop(e.insert(k, r)));
        });
    }
    pub fn pedir_pessoais(&self) {
        if self.pessoais.with_untracked(|p| matches!(p, Some(Ok(_)))) {
            return;
        }
        if self.demo.get_untracked() {
            return self.pessoais.set(Some(Ok(demo::demo().pessoais.clone())));
        }
        let (s, vez) = (*self, self.vez.get_value());
        self.pessoais.set(None);
        spawn_local(async move {
            let r = ponte::dados_pessoais().await;
            if s.vale(vez) {
                s.pessoais.set(Some(r.map_err(|e| s.falhou(&e))));
            }
        });
    }
    /// `None` enquanto não chega, ou se não houver.
    pub fn foto(&self, f: &FotoRef) -> Option<String> {
        if let Some(x) = self.fotos.with(|m| m.get(f).cloned()) {
            return x;
        }
        let (s, f, vez) = (*self, f.clone(), self.vez.get_value());
        if !self.demo.get_untracked() {
            spawn_local(async move {
                if s.fotos.with_untracked(|m| m.contains_key(&f)) {
                    return;
                }
                s.fotos.update_untracked(|m| drop(m.insert(f.clone(), None)));
                let r = ponte::foto(&f).await;
                if s.vale(vez) {
                    s.fotos.update(|m| drop(m.insert(f, r.ok())));
                } else {
                    s.fotos.update_untracked(|m| drop(m.remove(&f)));
                }
            });
        }
        None
    }
    /// Hora das aulas: a digitada pelo aluno vale mais que a do SIGAA.
    pub fn horas(&self) -> Vec<HoraAula> {
        let minhas = self.pessoal.with(|p| p.horas.clone());
        if !minhas.is_empty() {
            return minhas;
        }
        self.guardado.with(|g| g.as_ref().map(|g| g.horas.clone()).unwrap_or_default())
    }

    // ------------------------------------------------------------ do aluno

    pub fn mudar_pessoal(&self, f: impl FnOnce(&mut Pessoal)) {
        let s = *self;
        self.pessoal.update(f);
        if !self.demo.get_untracked() {
            let p = self.pessoal.get_untracked();
            spawn_local(async move {
                if let Err(e) = ponte::gravar_pessoal(&p).await {
                    s.avisar(e.mensagem);
                }
            });
        }
    }
    pub fn mudar_preferencias(&self, f: impl FnOnce(&mut Preferencias)) {
        let s = *self;
        let antes = self.preferencias.get_untracked();
        self.preferencias.update(f);
        if ponte::nativo() {
            let p = self.preferencias.get_untracked();
            spawn_local(async move {
                if let Err(e) = ponte::gravar_preferencias(&p).await {
                    s.preferencias.set(antes);
                    s.avisar(e.mensagem);
                }
            });
        }
    }

    // ------------------------------------------------------------ situação e versão

    pub fn ver_situacao(&self) {
        let s = *self;
        if !ponte::nativo() || self.demo.get_untracked() {
            return;
        }
        spawn_local(async move {
            let Ok(n) = ponte::situacao().await else { return };
            if s.demo.get_untracked() {
                return;
            }
            let voltou = s.situacao.with_untracked(|a| a.sigaa == EstadoSigaa::Fora) && n.sigaa == EstadoSigaa::NoAr;
            if s.situacao.with_untracked(|a| *a != n) {
                s.situacao.set(n);
            }
            if voltou && s.rota.get_untracked() != Rota::Inicio {
                s.atualizar(false);
            }
        });
    }
    fn ver_versao(&self) {
        const SEIS_HORAS: i64 = 6 * 3600;
        let s = *self;
        if util::segundos() - self.versao_vista_em.get_value() < SEIS_HORAS {
            return;
        }
        self.versao_vista_em.set_value(util::segundos());
        spawn_local(async move {
            if let Ok(Some(a)) = ponte::atualizacao(false).await
                && s.folha.get_untracked().is_none()
            {
                s.abrir_folha(Folha::Versao(a));
            }
        });
    }
}
