//! Cookies, redirecionamentos e navegação JSF.
//!
//! "Clicar" num link do SIGAA é reenviar o formulário da página com os campos escondidos mais o par do `onclick`
//! (`jsfcljs`), ou `jscook_action` no menu do portal. Por isso toda navegação parte do HTML da página anterior.
use crate::erro::{Erro, Resultado, TipoErro};
use crate::html::{carregar, decodificar, limpa, mais_proximo, re, sel, texto, url_do_sigaa};
use reqwest::header::{COOKIE, HeaderValue, LOCATION, SET_COOKIE};
use reqwest::{Client, Response};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use url::Url;

const UA: &str = "Mozilla/5.0 (compatible; bloco-app/0.1)";
const MAX_HTML: usize = 5 * 1024 * 1024;
const MAX_REDIRECIONAMENTOS: usize = 6;
pub(crate) const PORTAL: &str = "/sigaa/portais/discente/discente.jsf";
pub(crate) const TURMAS_ANTERIORES: &str = "/sigaa/portais/discente/turmas.jsf";
pub(crate) const AVA: &str = "/sigaa/ava/index.jsf";

#[derive(Debug, Clone, Copy)]
pub struct Prazos {
    pub pagina: Duration,
    /// O login inteiro, com todas as idas somadas.
    pub login: Duration,
    pub arquivo: Duration,
}
impl Default for Prazos {
    fn default() -> Self {
        Self { pagina: Duration::from_secs(20), login: Duration::from_secs(12), arquivo: Duration::from_secs(300) }
    }
}

/// Cliente HTTP do app: certificados da Mozilla embutidos, sem seguir redirecionamentos sozinho e só com HTTPS
/// (`permitir_http` é para os testes, com servidor local).
#[allow(deprecated)] // o `ring` compila para Android sem ferramentas extras; o aviso é só sobre algoritmos pós-quânticos
pub fn cliente_http(permitir_http: bool) -> Resultado<Client> {
    let falha = |_| Erro::novo(TipoErro::Outro, "Não foi possível preparar a conexão segura.");
    let raizes = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|_| Erro::novo(TipoErro::Outro, "Não foi possível preparar a conexão segura."))?
        .with_root_certificates(raizes)
        .with_no_client_auth();
    Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(!permitir_http)
        .redirect(reqwest::redirect::Policy::none())
        .referer(false)
        .user_agent(UA)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(falha)
}

fn traduzir(e: reqwest::Error) -> Erro {
    if e.is_timeout() {
        Erro::novo(TipoErro::Demorou, "O SIGAA demorou demais para responder. Tente de novo.")
    } else {
        // sem o texto do erro: ele traz o endereço, que pode ter dados da sessão
        Erro::novo(TipoErro::SemInternet, "Não foi possível falar com o SIGAA. Verifique sua internet.")
    }
}

/// O menu do aluno só aparece com o login feito.
fn tem_menu_aluno(html: &str) -> bool {
    re!(r"(?i)Menu Discente|form_menu_discente").is_match(html)
}
/// As páginas de dentro do SIGAA são JSF e trazem o `ViewState`; a tela de login, não. Sem isso, um professor que
/// escrevesse "Entrar no Sistema" num tópico faria a turma parecer sessão expirada.
fn tela_de_login(html: &str) -> bool {
    re!(r"(?i)logar\.do|user\.login|verTelaLogin|Entrar no Sistema").is_match(html)
        && !html.contains("javax.faces.ViewState")
        && !tem_menu_aluno(html)
}

/// Lê o corpo com limite de tamanho.
pub(crate) async fn ler_limitado(mut r: Response, max: usize) -> Resultado<Vec<u8>> {
    let grande = || Erro::novo(TipoErro::Outro, "Resposta do SIGAA grande demais.");
    if r.content_length().is_some_and(|n| n > max as u64) {
        return Err(grande());
    }
    let mut out = vec![];
    while let Some(p) = r.chunk().await.map_err(traduzir)? {
        if out.len() + p.len() > max {
            return Err(grande());
        }
        out.extend_from_slice(&p);
    }
    Ok(out)
}

/// No ar = a tela de login respondeu com o formulário de login (página de manutenção ou de erro não conta).
/// `Err`: não deu nem para conectar.
pub async fn sigaa_no_ar(http: &Client, base: &str) -> Resultado<bool> {
    let r = http.get(format!("{base}/sigaa/verTelaLogin.do")).timeout(Duration::from_secs(10)).send().await;
    let r = r.map_err(traduzir)?;
    if !r.status().is_success() {
        return Ok(false);
    }
    let html = decodificar(&ler_limitado(r, 2 * 1024 * 1024).await?);
    Ok(re!(r"(?i)logar\.do|user\.login").is_match(&html))
}

type Campos = Vec<(String, String)>;

fn por(campos: &mut Campos, k: &str, v: &str) {
    match campos.iter_mut().find(|(x, _)| x == k) {
        Some(c) => c.1 = v.to_string(),
        None => campos.push((k.to_string(), v.to_string())),
    }
}
fn escondidos(form: scraper::ElementRef) -> Campos {
    let mut campos = vec![];
    for i in form.select(sel!("input")) {
        let a = |n| i.value().attr(n);
        if let Some(n) = a("name").filter(|_| a("type").is_some_and(|t| t.eq_ignore_ascii_case("hidden"))) {
            por(&mut campos, n, a("value").unwrap_or_default());
        }
    }
    campos
}

/// Formulário que o link `jsfcljs(document.getElementById('form'),{'campo':'valor'},'')` enviaria.
fn formulario_do_link(html: &str, onclick: &str, padrao: &str) -> Resultado<(String, Campos)> {
    let m = re!(r"jsfcljs\(document\.getElementById\('([^']+)'\),\{([^}]*)\}")
        .captures(onclick)
        .ok_or_else(Erro::formato)?;
    let doc = carregar(html)?;
    let form = doc.select(sel!("form")).find(|f| f.value().attr("id") == Some(&m[1])).ok_or_else(Erro::formato)?;
    let mut campos = escondidos(form);
    for c in re!(r"'([^']+)':'([^']*)'").captures_iter(&m[2]) {
        por(&mut campos, &c[1], &c[2]);
    }
    Ok((form.value().attr("action").unwrap_or(padrao).to_string(), campos))
}

/// Link pelo texto exato: o `onclick` dele. O do menu da turma vale mais que um igual escrito pelo professor.
fn onclick_de(html: &str, rotulo: &str) -> Resultado<Option<String>> {
    let doc = carregar(html)?;
    let links: Vec<_> = doc.select(sel!("a[onclick]")).filter(|a| texto(*a) == rotulo).collect();
    let do_menu = |a: &&scraper::ElementRef| {
        a.select(sel!(".itemMenu")).next().is_some() || mais_proximo(**a, sel!(".itemMenu")).is_some()
    };
    let a = links.iter().find(do_menu).or(links.first());
    Ok(a.and_then(|a| a.value().attr("onclick")).map(str::to_string))
}

/// Item do menu do portal: `jscook_action` com um bean JSF, ex.: `#{relatorioNotasAluno.gerarRelatorio}`.
fn formulario_do_menu(portal: &str, bean: &str) -> Resultado<(String, Campos)> {
    let acao = re!(r"menu_form_menu_discente_[A-Za-z0-9_]+_menu:A\]#\{\s*([A-Za-z0-9_.]+)\s*\}")
        .captures_iter(portal)
        .find(|c| c[1].eq_ignore_ascii_case(bean))
        .map(|c| c[0].to_string())
        .ok_or_else(|| Erro::nao_encontrado("O SIGAA não oferece este item no menu."))?;
    let doc = carregar(portal)?;
    let form = doc
        .select(sel!(r#"input[name="menu:form_menu_discente"]"#))
        .next()
        .and_then(|i| mais_proximo(i, sel!("form")))
        .ok_or_else(Erro::formato)?;
    let mut campos = escondidos(form);
    por(&mut campos, "jscook_action", &acao);
    Ok((form.value().attr("action").unwrap_or(PORTAL).to_string(), campos))
}

/// A sessão de um aluno no SIGAA. Uma operação por vez: quem garante é a `Sessao`.
pub struct Cliente {
    http: Client,
    base: String,
    prazos: Prazos,
    cookies: BTreeMap<String, String>,
    /// Só depois do login confirmado a página de sessão expirada significa isso.
    logado: bool,
    fim: CancellationToken,
}

impl Cliente {
    pub fn novo(http: Client, base: &str, prazos: Prazos, fim: CancellationToken) -> Self {
        Self { http, base: base.trim_end_matches('/').into(), prazos, cookies: BTreeMap::new(), logado: false, fim }
    }

    fn guardar_cookies(&mut self, r: &Response) {
        for c in r.headers().get_all(SET_COOKIE).iter().filter_map(|v| v.to_str().ok()) {
            if let Some((k, v)) = c.split(';').next().and_then(|p| p.split_once('=')) {
                self.cookies.insert(k.trim().into(), v.trim().into());
            }
        }
    }

    /// Uma ida ao SIGAA, seguindo os redirecionamentos. Só fala com a origem configurada.
    async fn ir(&mut self, caminho: &str, corpo: Option<&Campos>, prazo: Duration) -> Resultado<Response> {
        let recusado = || Erro::novo(TipoErro::Outro, "O SIGAA tentou levar o app para outro endereço.");
        let mut url: Url = url_do_sigaa(caminho, &self.base).ok_or_else(recusado)?;
        let mut corpo = corpo;
        for _ in 0..=MAX_REDIRECIONAMENTOS {
            if self.logado && url.path().ends_with("/expirada.jsp") {
                return Err(Erro::sessao_expirada());
            }
            let mut req = match corpo {
                Some(c) => {
                    let b = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(c).finish();
                    self.http.post(url.clone()).header("content-type", "application/x-www-form-urlencoded").body(b)
                }
                None => self.http.get(url.clone()),
            }
            .timeout(prazo);
            let cookie = self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
            if let Ok(mut v) = HeaderValue::from_str(&cookie)
                && !cookie.is_empty()
            {
                v.set_sensitive(true);
                req = req.header(COOKIE, v);
            }
            let r = tokio::select! {
                biased;
                _ = self.fim.cancelled() => return Err(Erro::novo(TipoErro::Cancelado, "Sessão encerrada.")),
                r = req.send() => r.map_err(traduzir)?,
            };
            self.guardar_cookies(&r);
            let destino =
                r.headers().get(LOCATION).and_then(|l| l.to_str().ok()).filter(|_| r.status().is_redirection());
            let Some(destino) = destino else { return Ok(r) };
            let absoluto = url.join(destino).map_err(|_| recusado())?;
            url = url_do_sigaa(absoluto.as_str(), &self.base).ok_or_else(recusado)?;
            corpo = None;
        }
        Err(Erro::formato())
    }

    /// Corpo de uma resposta, parando se a sessão acabar.
    pub(crate) async fn corpo(&self, r: Response, max: usize) -> Resultado<Vec<u8>> {
        tokio::select! {
            biased;
            _ = self.fim.cancelled() => Err(Erro::novo(TipoErro::Cancelado, "Sessão encerrada.")),
            b = ler_limitado(r, max) => b,
        }
    }

    /// Página do SIGAA. Erro ou tela de login não seguem para os leitores: virariam uma página "vazia".
    async fn pagina(&self, r: Response) -> Resultado<String> {
        if !r.status().is_success() {
            return Err(Erro::fora_do_ar());
        }
        let html = decodificar(&self.corpo(r, MAX_HTML).await?);
        if self.logado && tela_de_login(&html) {
            return Err(Erro::sessao_expirada());
        }
        Ok(html)
    }

    pub async fn login(&mut self, usuario: &str, senha: &str) -> Resultado<()> {
        let prazo = self.prazos.login;
        tokio::time::timeout(prazo, self.entrar(usuario, senha))
            .await
            .map_err(|_| Erro::novo(TipoErro::Demorou, "O SIGAA demorou demais para responder. Tente de novo."))?
    }
    async fn entrar(&mut self, usuario: &str, senha: &str) -> Resultado<()> {
        let r = self.ir("/sigaa/verTelaLogin.do", None, self.prazos.pagina).await?;
        let tela = self.pagina(r).await?;
        if !re!(r"(?i)logar\.do|user\.login").is_match(&tela) {
            return Err(Erro::fora_do_ar()); // manutenção: a senha nem sai do aparelho
        }
        let campos = [("user.login", usuario), ("user.senha", senha), ("entrar", "Entrar")]
            .map(|(k, v)| (k.into(), v.into()))
            .to_vec();
        let r = self.ir("/sigaa/logar.do?dispatch=logOn", Some(&campos), self.prazos.pagina).await?;
        let html = self.pagina(r).await?;
        // no portal já aberto, "senha" e "inválido" podem ser só texto de um aviso ou de uma tarefa
        if !tem_menu_aluno(&html) {
            if re!(r"(?i)inv[aá]lid").is_match(&html) && re!(r"(?i)senha").is_match(&html) {
                return Err(Erro::novo(TipoErro::Credenciais, "Usuário ou senha inválidos."));
            }
            if tela_de_login(&html) || !re!(r"(?i)sair|portais").is_match(&html) {
                return Err(Erro::novo(TipoErro::Formato, "Não foi possível confirmar o login no SIGAA."));
            }
        }
        self.logado = true;
        Ok(())
    }

    pub async fn portal(&mut self) -> Resultado<String> {
        let r = self.ir(PORTAL, None, self.prazos.pagina).await?;
        let html = self.pagina(r).await?;
        if tem_menu_aluno(&html) { Ok(html) } else { Err(Erro::fora_do_ar()) }
    }

    pub(crate) async fn acao_menu(&mut self, portal: &str, bean: &str) -> Resultado<Response> {
        let (alvo, campos) = formulario_do_menu(portal, bean)?;
        let alvo = self.relativo(PORTAL, &alvo)?;
        self.ir(&alvo, Some(&campos), self.prazos.pagina).await
    }
    pub async fn pagina_do_menu(&mut self, portal: &str, bean: &str) -> Resultado<String> {
        let r = self.acao_menu(portal, bean).await?;
        self.pagina(r).await
    }

    /// `action` relativo à página onde o formulário está.
    fn relativo(&self, pagina: &str, action: &str) -> Resultado<String> {
        let b = Url::parse(&self.base).and_then(|b| b.join(pagina)).map_err(|_| Erro::formato())?;
        Ok(b.join(action).map_err(|_| Erro::formato())?.into())
    }

    async fn clicar_bruto(&mut self, html: &str, onclick: &str, pagina: &str, prazo: Duration) -> Resultado<Response> {
        let (alvo, campos) = formulario_do_link(html, onclick, pagina)?;
        let alvo = self.relativo(pagina, &alvo)?;
        self.ir(&alvo, Some(&campos), prazo).await
    }
    pub(crate) async fn clicar(&mut self, html: &str, onclick: &str, pagina: &str) -> Resultado<String> {
        let r = self.clicar_bruto(html, onclick, pagina, self.prazos.pagina).await?;
        self.pagina(r).await
    }

    /// Link do portal ou do menu da turma, pelo texto.
    pub(crate) async fn clicar_em(&mut self, html: &str, rotulo: &str, pagina: &str) -> Resultado<String> {
        let onclick = onclick_de(html, rotulo)?
            .ok_or_else(|| Erro::nao_encontrado(format!("O SIGAA não mostrou \"{rotulo}\".")))?;
        self.clicar(html, &onclick, pagina).await
    }

    /// Todas as turmas do aluno, por semestre.
    pub async fn turmas_anteriores(&mut self) -> Resultado<String> {
        let r = self.ir(TURMAS_ANTERIORES, None, self.prazos.pagina).await?;
        self.pagina(r).await
    }

    /// Material da turma: a resposta, ainda sem ler o corpo.
    pub(crate) async fn baixar(&mut self, ava: &str, id: &str) -> Resultado<Response> {
        let indisponivel = || Erro::nao_encontrado("O arquivo não está disponível no SIGAA.");
        let procurado = format!("'id':'{id}'");
        let onclick = {
            let doc = carregar(ava)?;
            doc.select(sel!("a[onclick]"))
                .filter_map(|a| a.value().attr("onclick"))
                .find(|o| limpa(o).replace("': '", "':'").contains(&procurado))
                .map(str::to_string)
        }
        .ok_or_else(indisponivel)?;
        let r = self.clicar_bruto(ava, &onclick, AVA, self.prazos.arquivo).await?;
        let tipo = tipo_do_corpo(&r);
        if !r.status().is_success() || tipo.contains("html") {
            return Err(indisponivel());
        }
        Ok(r)
    }

    pub(crate) async fn foto(&mut self, id: &str, key: &str) -> Resultado<Response> {
        self.ir(&format!("/shared/verFoto?idFoto={id}&key={key}"), None, self.prazos.pagina).await
    }
}

pub(crate) fn tipo_do_corpo(r: &Response) -> String {
    let v = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or_default();
    v.split(';').next().unwrap_or_default().trim().to_ascii_lowercase()
}
