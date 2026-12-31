//! SIGAA falso: servidor HTTP local com páginas fictícias. Guarda a "turma aberta" como o de verdade, então pedidos
//! misturados devolvem dados da turma errada e o teste percebe.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Default)]
pub struct Estado {
    pub manutencao: bool,
    pub expirada: bool,
    pub demora_ms: u64,
    pub sem_notas: bool,
    pub sem_plano: bool,
    /// Semestre novo, ainda sem matrícula.
    pub ferias: bool,
    /// Resposta do login: para onde redirecionar.
    pub desvio: Option<String>,
    pub grade: Option<String>,
    pub turma: String,
    /// HTML do professor na página de cada turma.
    pub do_professor: HashMap<String, String>,
    pub sala: Option<String>,
    pub pedidos: Vec<String>,
    pub corpos: Vec<String>,
    pub agora: usize,
    pub maximo: usize,
}
pub type Est = Arc<Mutex<Estado>>;

const MENU: &str = r#"<form id="form_menu" action="/sigaa/portais/discente/discente.jsf"><input type="hidden" name="menu:form_menu_discente" value="menu:form_menu_discente"><input type="hidden" name="javax.faces.ViewState" value="j_id1"></form>"#;

fn acao(bean: &str) -> String {
    format!("<script>['x','menu_form_menu_discente_j_id_jsp_9_menu:A]#{{ {bean} }}']</script>")
}
fn link(form: &str, campo: &str, id: &str, texto: &str) -> String {
    format!(
        r##"<a href="#" title="Acessar Turma Virtual" onclick="if(typeof jsfcljs == 'function'){{jsfcljs(document.getElementById('{form}'),{{'{campo}':'{campo}','id':'{id}'}},'');}}return false">{texto}</a>"##
    )
}

fn portal(e: &Estado) -> String {
    let t = |id: &str, nome: &str, h: &str| {
        format!(
            r#"<tr><td class="descricao">{}</td><td class="info">{}</td><td class="info"><center>{h} (03/08/2026 - 18/12/2026)</center></td></tr>"#,
            link("form_portal", "abrir", id, nome),
            e.sala.clone().unwrap_or_else(|| format!("Sala {id}"))
        )
    };
    let grade = if e.grade.is_some() { acao("portalDiscente.atestadoMatricula") } else { String::new() };
    let semestre = if e.ferias { "2027.1" } else { "2026.2" };
    let turmas = if e.ferias { String::new() } else { t("1", "REDES", "3N12") + &t("2", "BANCO DE DADOS", "4N12") };
    format!(
        r#"<html><body><img src="/shared/verFoto?idFoto=1000001&amp;key=0123456789abcdef0123456789abcdef">Menu Discente Semestre atual: {semestre} {MENU}{}{}{}{}{grade}
<form id="form_portal" action="/sigaa/portais/discente/discente.jsf"><input type="hidden" name="javax.faces.ViewState" value="j_id1"></form>{}
<table>{turmas}</table><table><tr><td>Matrícula:</td><td>2024000001</td></tr></table></body></html>"#,
        acao("relatorioNotasAluno.gerarRelatorio"),
        acao("declaracaoVinculo.emitirDeclaracao"),
        acao("atestadoFrequencia.emitirAtestadoFrequencia"),
        acao("matriculaGraduacao.verComprovanteSolicitacoes"),
        link("form_portal", "pessoais", "0", "Meus Dados Pessoais"),
    )
}

fn ava(e: &Estado) -> String {
    let turma = &e.turma;
    let extra = e.do_professor.get(turma).cloned().unwrap_or_default();
    let item = |r: &str| link("formMenu", "item", r, &format!(r#"<div class="itemMenu">{r}</div>"#));
    let menu: String = [
        "Frequência",
        "Ver Notas",
        "Participantes",
        "Plano de Ensino",
        "Avaliações",
        "Notícias",
        "Tarefas",
        "Visualizar Programa",
    ]
    .map(item)
    .concat();
    format!(
        r#"<html><body><form id="formMenu" action="/sigaa/ava/index.jsf"><input type="hidden" name="javax.faces.ViewState" value="j_id2"></form>
<form id="formAva" action="/sigaa/ava/index.jsf"></form>{extra}{menu}<div id="conteudo"><div class="topico"><h3>1. Aula da turma {turma} (05/08/2026 - 05/08/2026)</h3><div>{}</div></div></div></body></html>"#,
        link("formAva", "baixar", "ABCDEF012345", "Slides.pdf")
    )
}

pub struct Resposta(pub u16, pub Vec<(String, String)>, pub Vec<u8>);
fn html(s: impl Into<String>) -> Resposta {
    Resposta(200, vec![("Content-Type".into(), "text/html; charset=utf-8".into())], s.into().into_bytes())
}
fn ir(para: &str) -> Resposta {
    Resposta(302, vec![("Location".into(), para.into())], vec![])
}

fn responder(e: &mut Estado, metodo: &str, alvo: &str, cookie: &str, corpo: &str) -> Resposta {
    let c: HashMap<String, String> = url::form_urlencoded::parse(corpo.as_bytes()).into_owned().collect();
    let campo = |k: &str| c.get(k).map(String::as_str).unwrap_or_default();
    let caminho = alvo.split('?').next().unwrap();
    if e.manutencao {
        return html("<html><body>Sistema em manutenção</body></html>");
    }
    match caminho {
        "/sigaa/verTelaLogin.do" => {
            let mut r = html(
                r#"<html><body>Entrar no Sistema<form action="/sigaa/logar.do?dispatch=logOn"><input name="user.login"></form></body></html>"#,
            );
            r.1.push(("Set-Cookie".into(), "JSESSIONID=s1; Path=/sigaa; HttpOnly".into()));
            return r;
        }
        "/sigaa/logar.do" => {
            if let Some(d) = &e.desvio {
                return ir(d);
            }
            if campo("user.senha") != "certa" {
                return html("<html><body>Entrar no Sistema. Usuário e/ou senha inválidos</body></html>");
            }
            return ir("/sigaa/portais/discente/discente.jsf");
        }
        _ => {}
    }
    if e.expirada || !cookie.contains("JSESSIONID=s1") {
        return ir("/sigaa/expirada.jsp");
    }
    match (metodo, caminho) {
        ("GET", "/sigaa/portais/discente/turmas.jsf") => html(format!(
            r#"<html><body><form id="ft" action="/sigaa/portais/discente/turmas.jsf"></form><table class="listagem">
<tr><td class="periodo">2026.2</td></tr><tr><td>R1 - REDES</td><td>01</td><td>60h</td><td>3N12 (03/08/2026 - 18/12/2026)</td><td>{}</td></tr>
<tr><td>E1 - ÉTICA</td><td>01</td><td>30h</td><td>6N12 (03/08/2026 - 30/09/2026)</td><td>{}</td></tr>
<tr><td class="periodo">2026.1</td></tr><tr><td>L1 - LÓGICA</td><td>01</td><td>60h</td><td>2N12 (19/02/2026 - 29/05/2026)</td><td>{}</td></tr></table></body></html>"#,
            link("ft", "abrir", "1", "x"), link("ft", "abrir", "8", "x"), link("ft", "abrir", "9", "x")
        )),
        ("POST", "/sigaa/portais/discente/turmas.jsf") => {
            e.turma = campo("id").into();
            html(ava(e))
        }
        ("POST", "/sigaa/portais/discente/discente.jsf") => {
            let a = campo("jscook_action");
            if a.contains("relatorioNotas") {
                return if e.sem_notas { Resposta(500, vec![], vec![]) } else { html(include_str!("../paginas/notas.html")) };
            }
            if a.contains("declaracaoVinculo") {
                return Resposta(200, vec![("Content-Type".into(), "application/pdf".into())], b"%PDF-1.4 falso".to_vec());
            }
            if a.contains("atestadoFrequencia") {
                return html(r#"<html><body><div id="painel-erros"><ul><li>Prazo encerrado.</li></ul></div></body></html>"#);
            }
            if a.contains("verComprovante") {
                return html("<html><body><div id=\"conteudo\">Comprovante de Solicitações <script>x()</script></div></body></html>");
            }
            if a.contains("atestadoMatricula") {
                return html(e.grade.clone().unwrap_or_default());
            }
            if campo("pessoais") == "pessoais" {
                return html(include_str!("../paginas/perfil.html"));
            }
            e.turma = campo("id").into();
            html(ava(e))
        }
        ("POST", "/sigaa/ava/index.jsf") => match campo("id") {
            "Frequência" => html(ava(e).replace("</body>", "<table><tr><td>01/09/2026</td><td>2 Falta(s)</td></tr></table>Presenças Registradas: 10 Número de Aulas definidas pela CH do Componente: 72</body>")),
            "Ver Notas" => html(ava(e).replace("</body>", &format!("<table><tr><th>Matrícula</th></tr><tr><td>2024000001</td><td>A</td><td>{},0</td><td></td><td></td><td></td><td></td><td></td><td>2</td><td>--</td></tr></table></body>", e.turma))),
            "Participantes" => html(include_str!("../paginas/participantes.html")),
            "Plano de Ensino" if e.sem_plano => Resposta(500, vec![], vec![]),
            "Plano de Ensino" => html(include_str!("../paginas/plano.html")),
            "Notícias" => html(format!("<table><tr><th>Título</th><th>Data</th></tr><tr><td>Da turma {}</td><td>03/11/2026</td></tr></table>", e.turma)),
            "ABCDEF012345" => Resposta(200, vec![("Content-Type".into(), "application/pdf".into()), ("Content-Disposition".into(), "attachment; filename=\"../../Aula 1.pdf\"".into())], b"%PDF-1.4 aula".to_vec()),
            _ => html("<html><body></body></html>"),
        },
        ("GET", "/shared/verFoto") => Resposta(200, vec![("Content-Type".into(), "image/png".into())], b"png".to_vec()),
        _ => html(portal(e)),
    }
}

async fn atender(mut s: TcpStream, e: Est) -> Option<()> {
    let mut b = vec![];
    let fim = loop {
        let mut p = [0; 4096];
        let n = s.read(&mut p).await.ok().filter(|n| *n > 0)?;
        b.extend_from_slice(&p[..n]);
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let cab = String::from_utf8_lossy(&b[..fim]).into_owned();
    let valor = |k: &str| {
        cab.lines()
            .find_map(|l| {
                l.split_once(':').filter(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.trim().to_string())
            })
            .unwrap_or_default()
    };
    let total = fim + valor("content-length").parse::<usize>().unwrap_or(0);
    while b.len() < total {
        let mut p = [0; 4096];
        let n = s.read(&mut p).await.ok().filter(|n| *n > 0)?;
        b.extend_from_slice(&p[..n]);
    }
    let corpo = String::from_utf8_lossy(&b[fim..]).into_owned();
    let mut l = cab.lines().next()?.split(' ');
    let (metodo, alvo) = (l.next()?.to_string(), l.next()?.to_string());
    let demora = {
        let mut x = e.lock().unwrap();
        x.agora += 1;
        x.maximo = x.maximo.max(x.agora);
        x.pedidos.push(format!("{metodo} {alvo}"));
        x.corpos.push(corpo.clone());
        x.demora_ms
    };
    tokio::time::sleep(Duration::from_millis(demora)).await;
    let r = {
        let mut x = e.lock().unwrap();
        x.agora -= 1;
        responder(&mut x, &metodo, &alvo, &valor("cookie"), &corpo)
    };
    let mut out = format!("HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n", r.0, r.2.len());
    for (k, v) in r.1 {
        out += &format!("{k}: {v}\r\n");
    }
    out += "\r\n";
    s.write_all(out.as_bytes()).await.ok()?;
    s.write_all(&r.2).await.ok()?;
    s.shutdown().await.ok()
}

pub async fn subir() -> (String, Est) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let e = Est::default();
    let e2 = e.clone();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            tokio::spawn(atender(s, e2.clone()));
        }
    });
    (base, e)
}
