//! Seções da turma virtual abertas pelo menu: participantes, plano, avaliações, notícias e tarefas.
use crate::erro::Resultado;
use crate::html::{carregar, filhos, limpa, pega, proximo_irmao, re, sel, texto};
use crate::tipos::*;
use regex::Regex;
use scraper::{ElementRef, Html};

/// `/shared/verFoto?idFoto=123&key=<hex>`; só aceita o formato esperado.
pub fn ler_foto(src: Option<&str>) -> Option<FotoRef> {
    let src = src?.replace("&amp;", "&");
    if !src.contains("verFoto") {
        return None;
    }
    let (mut id, mut key) = (String::new(), String::new());
    for (k, v) in url::form_urlencoded::parse(src.split_once('?')?.1.as_bytes()) {
        match &*k {
            "idFoto" => id = v.into_owned(),
            "key" => key = v.into_owned(),
            _ => {}
        }
    }
    foto_valida(&id, &key).then_some(FotoRef { id, key })
}
pub fn foto_valida(id: &str, key: &str) -> bool {
    re!(r"^[0-9]{1,12}$").is_match(id) && re!(r"^[A-Za-z0-9]{8,64}$").is_match(key)
}

/// A tabela que vem depois do `fieldset` cuja legenda casa (ou a que está dentro dele).
pub(crate) fn tabela_da_legenda<'a>(doc: &'a Html, legenda: &Regex) -> Option<ElementRef<'a>> {
    let leg = doc.select(sel!("legend")).find(|l| legenda.is_match(&texto(*l)))?;
    let campo = leg.ancestors().filter_map(ElementRef::wrap).find(|e| e.value().name() == "fieldset")?;
    campo
        .next_siblings()
        .filter_map(ElementRef::wrap)
        // outra legenda antes da tabela: esta lista está vazia, e a tabela seguinte é da próxima
        .take_while(|e| e.value().name() != "fieldset")
        .find(|e| e.value().name() == "table")
        .or_else(|| campo.select(sel!("table")).next())
}

struct Linha(Vec<(String, String)>);
impl Linha {
    fn campo(&self, rotulo: &str) -> String {
        self.0.iter().find(|(k, _)| k == rotulo).map(|(_, v)| v.clone()).unwrap_or_default()
    }
}
struct Tabela {
    inicio: String,
    linhas: Vec<Linha>,
    rotulos: Vec<String>,
}

/// Tabelas com uma linha de cabeçalho (`th`) que tem todos os rótulos pedidos. O SIGAA às vezes põe um título
/// ("Referências Básicas") numa linha acima do cabeçalho.
fn tabelas(doc: &Html, pedidos: &[&str]) -> Vec<Tabela> {
    let mut out = vec![];
    for t in doc.select(sel!("table")) {
        let trs: Vec<ElementRef> = t.select(sel!("tr")).collect();
        let ths = |tr: &ElementRef| filhos(*tr, &["th"]).into_iter().map(texto).collect::<Vec<_>>();
        let Some(i) = trs.iter().position(|tr| {
            let h: Vec<String> = ths(tr).iter().map(|x| x.to_lowercase()).collect();
            pedidos.iter().all(|r| h.contains(&r.to_lowercase()))
        }) else {
            continue;
        };
        let rotulos = ths(&trs[i]);
        let linhas = trs[i + 1..]
            .iter()
            .map(|tr| filhos(*tr, &["td"]))
            .filter(|tds| tds.len() >= 2)
            .map(|tds| Linha(rotulos.iter().cloned().zip(tds.into_iter().map(texto)).collect()))
            .collect();
        out.push(Tabela { inicio: texto(t).chars().take(80).collect(), linhas, rotulos });
    }
    out
}

/// Valor depois de "rótulo:", até o próximo rótulo conhecido.
fn rotulo(txt: &str, nome: &str) -> Option<String> {
    let r =
        Regex::new(&format!(r"(?i){nome}:\s*(.*?)\s*(?:(?:Departamento|Formação|Curso|Matrícula|Usuário|E-?mail):|$)"))
            .ok()?;
    Some(pega(txt, &r)).filter(|v| !v.is_empty())
}

struct Pessoa {
    nome: String,
    foto: Option<FotoRef>,
    txt: String,
}
fn pessoas(doc: &Html, legenda: &Regex) -> Vec<Pessoa> {
    let Some(tab) = tabela_da_legenda(doc, legenda) else { return vec![] };
    tab.select(sel!("td"))
        .filter_map(|td| {
            let nome = td.select(sel!("strong")).next().map(texto).filter(|n| !n.is_empty())?;
            let txt = texto(td);
            if !re!(r"(?i)Usu[áa]rio:").is_match(&txt) {
                return None;
            }
            let foto = td
                .prev_siblings()
                .find_map(ElementRef::wrap)
                .and_then(|p| p.select(sel!(r#"img[src*="verFoto"]"#)).next())
                .and_then(|i| ler_foto(i.value().attr("src")));
            Some(Pessoa { nome, foto, txt })
        })
        .collect()
}

pub fn ler_participantes(html: &str) -> Resultado<Participantes> {
    let doc = carregar(html)?;
    let docentes = pessoas(&doc, re!(r"(?i)^(docentes?|professor(es)?)\b"))
        .into_iter()
        .map(|p| Docente {
            departamento: rotulo(&p.txt, "Departamento"),
            formacao: rotulo(&p.txt, "Formação"),
            usuario: rotulo(&p.txt, "Usuário"),
            email: rotulo(&p.txt, "E-?mail"),
            nome: p.nome,
            foto: p.foto,
        })
        .collect();
    let discentes = pessoas(&doc, re!(r"(?i)^(discentes?|alunos?)\b"))
        .into_iter()
        .map(|p| Discente {
            curso: rotulo(&p.txt, "Curso"),
            matricula: rotulo(&p.txt, "Matrícula"),
            usuario: rotulo(&p.txt, "Usuário"),
            email: rotulo(&p.txt, "E-?mail"),
            nome: p.nome,
            foto: p.foto,
        })
        .collect();
    Ok(Participantes { docentes, discentes })
}

pub fn ler_plano(html: &str) -> Resultado<PlanoEnsino> {
    let doc = carregar(html)?;
    let campo = |r: &Regex| {
        let th = doc.select(sel!("th")).find(|e| r.is_match(&texto(*e)))?;
        Some(texto(proximo_irmao(th, "td")?)).filter(|v| !v.is_empty())
    };
    let cronograma = tabelas(&doc, &["Início", "Fim", "Descrição"])
        .first()
        .map(|t| {
            t.linhas
                .iter()
                .map(|l| Cronograma {
                    inicio: l.campo("Início"), fim: l.campo("Fim"), descricao: l.campo("Descrição")
                })
                .filter(|c| !c.descricao.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let avaliacoes = tabelas(&doc, &["Data", "Descrição"])
        .iter()
        .find(|t| !t.linhas.is_empty() && !t.rotulos.iter().any(|r| r == "Início"))
        .map(datas)
        .unwrap_or_default();
    let materiais = tabelas(&doc, &["Tipo de material", "Descrição"]);
    let refs = |tipo: &Regex| {
        materiais
            .iter()
            .find(|t| re!(r"(?i)^Refer[êe]ncias").is_match(&t.inicio) && tipo.is_match(&t.inicio))
            .map(|t| {
                t.linhas
                    .iter()
                    .map(|l| Referencia { tipo: l.campo("Tipo de material"), descricao: l.campo("Descrição") })
                    .filter(|r| !r.descricao.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok(PlanoEnsino {
        metodologia: campo(re!(r"(?i)^Metodologia")),
        avaliacao: campo(re!(r"(?i)^Procedimentos de Avalia")),
        atendimento: campo(re!(r"(?i)^Hor[áa]rio de atendimento")),
        cronograma,
        avaliacoes,
        basicas: refs(re!(r"(?i)^Refer[êe]ncias\s+B[áa]sicas")),
        complementares: refs(re!(r"(?i)^Refer[êe]ncias\s+Complementares")),
    })
}

fn datas(t: &Tabela) -> Vec<DataAvaliacao> {
    t.linhas
        .iter()
        .map(|l| DataAvaliacao { data: l.campo("Data"), hora: l.campo("Hora"), descricao: l.campo("Descrição") })
        .filter(|d| !d.data.is_empty())
        .collect()
}

pub fn ler_datas_avaliacao(html: &str) -> Resultado<Vec<DataAvaliacao>> {
    Ok(tabelas(&carregar(html)?, &["Data", "Hora", "Descrição"]).first().map(datas).unwrap_or_default())
}

pub fn ler_noticias(html: &str) -> Resultado<Vec<Noticia>> {
    let ts = tabelas(&carregar(html)?, &["Título", "Data"]);
    Ok(ts
        .first()
        .map(|t| t.linhas.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|l| Noticia { titulo: l.campo("Título"), data: l.campo("Data") })
        .filter(|n| !n.titulo.is_empty())
        .collect())
}

pub fn ler_tarefas_turma(html: &str) -> Resultado<Vec<TarefaTurma>> {
    let ts = tabelas(&carregar(html)?, &["Título", "Período de Entrega"]);
    Ok(ts
        .first()
        .map(|t| t.linhas.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|l| TarefaTurma {
            titulo: l.campo("Título"),
            periodo: l.campo("Período de Entrega"),
            nota: limpa(&l.campo("Possui Nota")).to_lowercase().starts_with("sim"),
            envios: l.campo("Envios").parse().unwrap_or(0),
        })
        .filter(|t| !t.titulo.is_empty())
        .collect())
}
