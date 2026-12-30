//! Dados pessoais, programa da disciplina e relatórios para imprimir.
use crate::erro::Resultado;
use crate::html::{carregar, filhos, limpa, pega, proximo_irmao, re, sel, texto, texto_da_pagina};
use crate::tipos::*;
use ego_tree::iter::Edge;
use scraper::ElementRef;

/// Texto com as quebras de linha de `<br>`, `<p>` e `<li>`, sem espaços sobrando.
fn com_quebras(el: ElementRef) -> String {
    let mut t = String::new();
    for e in el.traverse() {
        match e {
            Edge::Open(n) => {
                if let Some(x) = n.value().as_text() {
                    t.push_str(&x.replace(['\r', '\n', '\t'], " "));
                } else if n.value().as_element().is_some_and(|x| x.name() == "br") {
                    t.push('\n');
                }
            }
            Edge::Close(n) => {
                if n.value().as_element().is_some_and(|x| matches!(x.name(), "p" | "div" | "li" | "tr")) {
                    t.push('\n');
                }
            }
        }
    }
    let linhas = t.split('\n').map(limpa).collect::<Vec<_>>().join("\n");
    re!(r"\n{3,}").replace_all(&linhas, "\n\n").trim().to_string()
}

/// O que a célula mostra a quem olha a página: do `<select>`, só a opção escolhida; de campo de texto, o que está
/// escrito nele; de opções de marcar, só as marcadas.
fn valor_visivel(cel: ElementRef) -> String {
    fn marcavel(e: ElementRef) -> bool {
        matches!(e.attr("type"), Some("radio" | "checkbox"))
    }
    fn junta(el: ElementRef, desmarcados: &[&str], t: &mut String) {
        for n in el.children() {
            if let Some(x) = n.value().as_text() {
                t.push_str(x);
                continue;
            }
            let Some(e) = ElementRef::wrap(n) else { continue };
            match e.value().name() {
                "script" | "style" | "button" => {}
                "select" => {
                    for o in e.select(sel!("option[selected]")).map(texto) {
                        if !re!(r"(?i)^\W*(selecion.*|escolh.*)?$").is_match(&o) {
                            t.push_str(&format!(" {o} "));
                        }
                    }
                }
                "input" => {
                    if matches!(e.attr("type").unwrap_or("text").to_lowercase().as_str(), "text" | "tel" | "email") {
                        t.push_str(e.attr("value").unwrap_or_default());
                    }
                }
                "label"
                    if e.attr("for").is_some_and(|f| desmarcados.contains(&f))
                        || e.select(sel!("input")).any(|i| marcavel(i) && i.attr("checked").is_none()) => {}
                _ => junta(e, desmarcados, t),
            }
        }
    }
    let desmarcados: Vec<&str> = cel
        .select(sel!("input[id]"))
        .filter(|i| marcavel(*i) && i.attr("checked").is_none())
        .filter_map(|i| i.attr("id"))
        .collect();
    let mut t = String::new();
    junta(cel, &desmarcados, &mut t);
    limpa(&re!(r"(?i)\(clique[^)]*\)").replace_all(&t, " ")) // dica do formulário, não valor
}

/// Uma célula às vezes traz mais de um campo: "(47) 3333-0000 Celular: (47) 99999-0000".
fn separar(rotulo: &str, valor: &str) -> Vec<(String, String)> {
    let mut campos = vec![];
    let (mut nome, mut de) = (rotulo.to_string(), 0);
    for m in
        re!(r"\b(Celular|Fax|Ramal|UF|Estado|Cidade|Munic[íi]pio|N[úu]mero|Complemento|Bairro|CEP):").find_iter(valor)
    {
        campos.push((
            std::mem::replace(&mut nome, m.as_str().trim_end_matches(':').into()),
            limpa(&valor[de..m.start()]),
        ));
        de = m.end();
    }
    campos.push((nome, limpa(&valor[de..])));
    campos.retain(|(_, v)| v.chars().any(char::is_alphanumeric)); // "()" é telefone vazio
    campos
}

/// Só os 2 últimos dígitos aparecem: 123.456.789-20 -> *********20.
pub fn mascarar(valor: &str) -> String {
    let d: Vec<char> = valor.chars().filter(char::is_ascii_digit).collect();
    if d.len() < 4 {
        return valor.to_string();
    }
    let fim: String = d[d.len() - 2..].iter().collect();
    format!("{}{fim}", "*".repeat((d.len() - 2).max(3)))
}

/// Só o que o app mostra. A página também tem dados bancários e socioeconômicos, que nem são lidos.
const SECOES: [&str; 4] = ["dados gerais", "documentos", "endereço", "contatos"];

/// "Meus Dados Pessoais": pares "Rótulo:" valor; linhas de uma célula só são títulos de seção.
pub fn ler_dados_pessoais(html: &str) -> Resultado<DadosPessoais> {
    let doc = carregar(html)?;
    let mut secoes: Vec<SecaoPerfil> = vec![];
    let mut atual = SecaoPerfil { titulo: "Dados gerais".into(), campos: vec![] };
    let tabela = doc.select(sel!("table.formulario")).find(|t| t.select(sel!("tr")).count() > 5);
    for tr in tabela.iter().flat_map(|t| t.select(sel!("tr"))) {
        let cel: Vec<String> = filhos(tr, &["td", "th"]).into_iter().map(valor_visivel).collect();
        let cheias = cel.iter().filter(|c| !c.is_empty()).count();
        if cheias == 0 {
            continue;
        }
        if cheias == 1 && !cel[0].is_empty() && !cel[0].ends_with(':') {
            let nova = SecaoPerfil { titulo: cel[0].clone(), campos: vec![] };
            let velha = std::mem::replace(&mut atual, nova);
            if !velha.campos.is_empty() {
                secoes.push(velha);
            }
            continue;
        }
        for (i, c) in cel.iter().enumerate() {
            let Some(rotulo) = c.strip_suffix(':').map(str::trim) else { continue };
            let Some(valor) = cel.get(i + 1).filter(|v| !v.is_empty() && !v.ends_with(':')) else { continue };
            for (rotulo, valor) in separar(rotulo, valor) {
                let documento =
                re!(r"(?i)^(cpf|rg|t[íi]tulo de eleitor|certificado militar|passaporte|n[úu]mero do documento|identidade|pis|nis)")
                    .is_match(&rotulo);
                let valor = if documento { mascarar(&valor) } else { valor };
                atual.campos.push(CampoPerfil { rotulo, valor });
            }
        }
    }
    if !atual.campos.is_empty() {
        secoes.push(atual);
    }
    secoes.retain(|s| SECOES.contains(&s.titulo.to_lowercase().as_str()));
    Ok(DadosPessoais { secoes })
}

/// "Visualizar Programa": componente, carga horária, ementa, objetivos e conteúdo.
pub fn ler_programa(html: &str) -> Resultado<Programa> {
    let doc = carregar(html)?;
    let campo = |r: &regex::Regex| {
        let th = doc.select(sel!("th")).find(|e| r.is_match(&texto(*e)))?;
        Some(com_quebras(proximo_irmao(th, "td")?)).filter(|v| !v.is_empty())
    };
    Ok(Programa {
        componente: campo(re!(r"(?i)^Componente Curricular")),
        carga_horaria: campo(re!(r"(?i)^Carga Hor[áa]ria")),
        unidade: campo(re!(r"(?i)^Unidade Respons[áa]vel")),
        tipo: campo(re!(r"(?i)^Tipo do Componente")),
        modalidade: campo(re!(r"(?i)^Modalidade")),
        periodo: Some(pega(&texto_da_pagina(&doc), re!(r"(?i)Ano-Per[íi]odo:\s*(\d{4}\.\d)")))
            .filter(|v| !v.is_empty()),
        ementa: campo(re!(r"(?i)^Ementa")),
        objetivos: campo(re!(r"(?i)^Objetivos")),
        conteudo: campo(re!(r"(?i)^Conte[úu]do")),
    })
}

/// Mensagem que o SIGAA mostra no topo da página ("Usuário não autorizado…").
pub fn mensagem_de_erro(html: &str) -> Option<String> {
    let doc = carregar(html).ok()?;
    let painel = doc.select(sel!("#painel-erros li")).next().map(texto).filter(|t| t.chars().count() >= 3);
    let t = painel.or_else(|| {
        let p = texto_da_pagina(&doc);
        re!(r"(?i)Usu[áa]rio n[ãa]o autorizado[^.]{0,60}\.?").find(&p).map(|m| m.as_str().to_string())
    })?;
    Some(crate::html::cortar(&t, 160))
}

/// Nada de script nem de rede; só os estilos que vêm dentro do documento.
pub const CSP_RELATORIO: &str = "default-src 'none'; style-src 'unsafe-inline'";

/// Folha fixa (nada vem do SIGAA), parecida com a do relatório original.
const ESTILO_RELATORIO: &str = "body{font-family:Arial,sans-serif;font-size:12px;color:#000;margin:16px}\
table{border-collapse:collapse;width:100%;margin:6px 0}\
th,td{padding:3px 5px;text-align:left;vertical-align:top}th{font-weight:bold}\
table.listagem th,table.listagem td,table.formulario th,table.formulario td{border:1px solid #999}\
caption,h1,h2,h3,h4{font-weight:bold;margin:8px 0 4px}\
h2{font-size:15px}h3{font-size:13px}h4{font-size:12px}";

/// Tags que passam. As de `DESCARTAR` somem com tudo dentro; qualquer outra some, mas o conteúdo fica.
const TAGS: [&str; 35] = [
    "p", "div", "span", "br", "hr", "b", "strong", "i", "em", "u", "small", "sub", "sup", "font", "center", "h1", "h2",
    "h3", "h4", "h5", "h6", "ul", "ol", "li", "table", "caption", "thead", "tbody", "tfoot", "tr", "td", "th", "col",
    "colgroup", "pre",
];
const DESCARTAR: [&str; 24] = [
    "style", "script", "link", "iframe", "frame", "object", "embed", "form", "noscript", "base", "meta", "img", "svg",
    "math", "video", "audio", "input", "button", "select", "textarea", "template", "title", "head", "canvas",
];

/// Só declarações simples: sem parênteses (url, image-set, expression…), escapes nem @regras.
fn estilo_seguro(css: &str) -> String {
    css.split(';')
        .map(str::trim)
        .filter(|d| re!(r#"^[A-Za-z-]+\s*:\s*[^(){}\\@<>"']+$"#).is_match(d))
        .collect::<Vec<_>>()
        .join(";")
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Relatório do SIGAA (comprovante) reescrito do zero, só com as tags e os atributos permitidos, para virar PDF no
/// aparelho. O documento ainda leva uma CSP que proíbe script e rede, como segunda barreira.
pub fn sanitizar_relatorio(html: &str) -> Resultado<String> {
    let doc = carregar(html)?;
    let mut out = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{CSP_RELATORIO}\"><style>{ESTILO_RELATORIO}</style></head><body>"
    );
    let raiz = doc.select(sel!("#conteudo")).next().or_else(|| doc.select(sel!("body")).next());
    let mut fora = 0usize; // dentro de quantas tags descartadas
    for e in raiz.iter().flat_map(|r| r.children()).flat_map(|n| n.traverse()) {
        match e {
            Edge::Open(n) => {
                if let Some(t) = n.value().as_text().filter(|_| fora == 0) {
                    out.push_str(&escapar(t));
                }
                let Some(el) = n.value().as_element() else { continue };
                let nome = el.name();
                if DESCARTAR.contains(&nome) {
                    fora += 1;
                }
                if fora > 0 || !TAGS.contains(&nome) {
                    continue;
                }
                out.push('<');
                out.push_str(nome);
                for (k, v) in el.attrs() {
                    let v = match k {
                        "style" => estilo_seguro(v),
                        "class" | "align" | "valign" | "colspan" | "rowspan" | "width" => v.to_string(),
                        _ => continue,
                    };
                    if !v.is_empty() {
                        out.push_str(&format!(" {k}=\"{}\"", escapar(&v)));
                    }
                }
                out.push('>');
            }
            Edge::Close(n) => {
                let Some(el) = n.value().as_element() else { continue };
                let nome = el.name();
                if DESCARTAR.contains(&nome) {
                    fora -= 1;
                } else if fora == 0 && TAGS.contains(&nome) && !matches!(nome, "br" | "hr" | "col") {
                    out.push_str(&format!("</{nome}>"));
                }
            }
        }
    }
    out.push_str("</body></html>");
    Ok(out)
}
