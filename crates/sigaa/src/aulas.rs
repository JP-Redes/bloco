//! Turma virtual: aulas publicadas, novidades, frequência e notas por avaliação.
use crate::erro::Resultado;
use crate::html::{HOST_SIGAA, carregar, cortar, filhos, limpa, mais_proximo, pega, re, sel, texto, texto_da_pagina};
use crate::tipos::*;
use ego_tree::{NodeId, NodeRef};
use scraper::{ElementRef, Html, Node};
use std::collections::{HashMap, HashSet};
use url::Url;

/// "Mapa de Frequências". `None`: nada lançado.
pub fn ler_frequencia(html: &str) -> Resultado<Option<Frequencia>> {
    let doc = carregar(html)?;
    let t = texto_da_pagina(&doc);
    let mut dias = vec![];
    for tr in doc.select(sel!("tr")) {
        let tds = filhos(tr, &["td"]);
        let [a, b] = tds.as_slice() else { continue };
        let d = texto(*a);
        if !re!(r"^\d{2}/\d{2}/\d{4}$").is_match(&d) {
            continue;
        }
        let situacao = texto(*b);
        let faltas = pega(&situacao, re!(r"(?i)(\d+)\s*Falta")).parse().unwrap_or(0);
        dias.push(DiaFrequencia { data: d[..5].to_string(), situacao, faltas });
    }
    let f = Frequencia {
        presencas: pega(&t, re!(r"(?i)Presenças Registradas:\s*(\d+)")),
        aulas_registradas: pega(&t, re!(r"(?i)Número de Aulas com Registro de Frequência:\s*(\d+)")),
        pct_registradas: pega(&t, re!(r"(?i)Aulas com Registro de Frequência:\s*([\d.,]+)%")),
        aulas_ch: pega(&t, re!(r"(?i)definidas pela CH do Componente:\s*(\d+)")),
        pct_ch: pega(&t, re!(r"(?i)em relação a CH:\s*([\d.,]+)%")),
        dias,
    };
    Ok((!f.dias.is_empty() || !f.aulas_ch.is_empty()).then_some(f))
}

/// "Ver Notas": colunas AV1 AV2 AV3 Nota | Reposição | Resultado | Faltas | Sit.
pub fn ler_avaliacoes(html: &str) -> Resultado<Option<Avaliacoes>> {
    let doc = carregar(html)?;
    for tr in doc.select(sel!("tr")) {
        let tds = filhos(tr, &["td"]);
        if tds.len() < 10 || !re!(r"^\d{8,}$").is_match(&texto(tds[0])) {
            continue;
        }
        let v = |i: usize| {
            let x = texto(tds[i]);
            if x == "--" { String::new() } else { x }
        };
        return Ok(Some(Avaliacoes { av1: v(2), av2: v(3), av3: v(4), nota: v(5), reposicao: v(6) }));
    }
    Ok(None)
}

/// Barra lateral: "Aulas (Ministradas/Total): 76 / 72 106%".
pub fn ler_andamento(html: &str) -> Resultado<Option<Andamento>> {
    let t = texto_da_pagina(&carregar(html)?);
    Ok(re!(r"(?i)Aulas \(Ministradas/Total\):\s*(\d+)\s*/\s*(\d+)\s*(\d+)%").captures(&t).map(|c| Andamento {
        ministradas: c[1].into(),
        total: c[2].into(),
        pct: c[3].into(),
    }))
}

/// Barra lateral "Atividades": "28/10 Novo conteúdo adicionado 14/10 Novo Tópico de Aula: …".
pub fn ler_novidades(html: &str) -> Resultado<Vec<Novidade>> {
    let t = texto_da_pagina(&carregar(html)?);
    let Some(ini) = re!(r"\bAtividades\s+(\d{2}/\d{2}\s)").captures(&t).and_then(|c| c.get(1)) else {
        return Ok(vec![]);
    };
    let resto = &t[ini.start()..];
    let Some(fim) = re!(r"\s+Avaliações\b").find(resto) else { return Ok(vec![]) };
    let bloco = &resto[..fim.start()];
    let cortes: Vec<usize> = re!(r"\b\d{2}/\d{2}\s").find_iter(bloco).map(|m| m.start()).take(200).collect();
    Ok(cortes
        .iter()
        .enumerate()
        .map(|(i, ini)| limpa(&bloco[*ini..cortes.get(i + 1).copied().unwrap_or(bloco.len())]))
        .filter(|x| x.len() > 6)
        .map(|x| Novidade { data: x[..5].to_string(), texto: x[6..].to_string() })
        .collect())
}

/// "Participantes": tabela logo depois da legenda "Docentes (N)", nome em `strong`.
pub fn ler_professores(html: &str) -> Resultado<Vec<String>> {
    let doc = carregar(html)?;
    let mut nomes: Vec<String> = vec![];
    if let Some(tab) = crate::turma::tabela_da_legenda(&doc, re!(r"(?i)^(docentes?|professor(es)?)\s*(\(\d+\))?$")) {
        for e in tab.select(sel!("strong")) {
            let t = texto(e);
            if !t.is_empty() && !nomes.contains(&t) {
                nomes.push(t);
            }
        }
    }
    Ok(nomes)
}

/// Id do arquivo num link da lista de materiais: `jsfcljs(formAva, {…, 'id':'HEX'})`.
pub fn id_arquivo(onclick: &str) -> Option<String> {
    if !onclick.contains("formAva") || !onclick.contains("listaMateriais") {
        return None;
    }
    re!(r"'id'\s*:\s*'([A-Za-z0-9]{8,64})'").captures(onclick).map(|c| c[1].to_string())
}

const MAX_TOPICOS: usize = 500;
const MAX_ITENS: usize = 2000;
const MAX_DESCRICAO: usize = 2000;
/// Cabeçalho de tópico é curto: elemento com mais texto que isso nunca é cabeçalho.
const MAX_TEXTO_CAB: usize = 400;

// "5. HTTP (02/09/2026 - 02/09/2026)", "17 - Avaliação 03 (…)": a numeração sai do título.
// Aula cancelada vem com uma data só: "Não Haverá Aula (15/12/2026)".
fn cabecalho(l: &str) -> Option<(String, String, String)> {
    let c = re!(r"^(?:\d+\s*[.\-–]\s*)?(.+?)\s*\((\d{2}/\d{2})/\d{4}(?:\s*-\s*(\d{2}/\d{2})/\d{4})?\)$").captures(l)?;
    let fim = c.get(3).map_or(&c[2], |m| m.as_str()).to_string();
    Some((limpa(&c[1]), c[2].to_string(), fim))
}

type No<'a> = NodeRef<'a, Node>;

/// Texto de cada elemento, de baixo para cima, só dos de texto curto (os outros ficam de fora). Assim achar os
/// cabeçalhos custa tempo linear no tamanho da página.
fn textos_curtos(nos: &[No]) -> HashMap<NodeId, String> {
    let teto = MAX_TEXTO_CAB * 4; // folga para os espaços que limpa() junta
    let mut m: HashMap<NodeId, String> = HashMap::new();
    let mut longos: HashSet<NodeId> = HashSet::new();
    for no in nos.iter().rev() {
        if !no.value().is_element() {
            continue;
        }
        let mut t = String::new();
        let mut longo = false;
        for f in no.children() {
            let parte = match f.value() {
                Node::Text(x) => &**x,
                Node::Element(_) => match m.get(&f.id()) {
                    Some(x) => x.as_str(),
                    None => {
                        longo = longos.contains(&f.id());
                        ""
                    }
                },
                _ => continue,
            };
            if longo || t.len() + parte.len() > teto {
                longo = true;
                break;
            }
            t.push_str(parte);
        }
        if longo {
            longos.insert(no.id());
        } else {
            m.insert(no.id(), t);
        }
    }
    m
}

/// Menor elemento que contém todos os nós. Linear: cada ancestral é visitado uma vez só.
fn ancestral_comum<'a>(nos: &[No<'a>]) -> No<'a> {
    let cadeia: Vec<No<'a>> = nos[0].ancestors().collect();
    let mut pos: HashMap<NodeId, usize> = cadeia.iter().enumerate().map(|(i, n)| (n.id(), i)).collect();
    let mut max = 0;
    for c in nos {
        let mut caminho = vec![];
        let mut achou = None;
        for x in c.ancestors() {
            if let Some(p) = pos.get(&x.id()) {
                achou = Some(*p);
                break;
            }
            caminho.push(x.id());
        }
        let p = achou.unwrap_or(cadeia.len() - 1);
        for y in caminho {
            pos.insert(y, p);
        }
        max = max.max(p);
    }
    cadeia[max]
}

const BLOCOS: [&str; 20] = [
    "p",
    "div",
    "br",
    "li",
    "ul",
    "ol",
    "tr",
    "td",
    "table",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "blockquote",
    "pre",
    "hr",
    "center",
    "section",
];

/// O que o professor escreveu em cada tópico: o texto entre um cabeçalho e o próximo, sem os links (que viram itens)
/// nem o menu. Só olha dentro do menor elemento que contém os cabeçalhos, para não pegar rodapé nem barra lateral.
fn descricoes(cabs: &[No]) -> Vec<String> {
    let indice: HashMap<NodeId, usize> = cabs.iter().enumerate().map(|(i, c)| (c.id(), i)).collect();
    let mut textos = vec![String::new(); cabs.len()];
    let mut atual: Option<usize> = None;
    enum Passo<'a> {
        Entra(No<'a>),
        Quebra,
    }
    let mut pilha: Vec<Passo> = ancestral_comum(cabs).children().rev().map(Passo::Entra).collect();
    while let Some(p) = pilha.pop() {
        let no = match p {
            Passo::Quebra => {
                if let Some(i) = atual {
                    textos[i].push('\n');
                }
                continue;
            }
            Passo::Entra(no) => no,
        };
        if let Some(t) = no.value().as_text() {
            if let Some(i) = atual {
                textos[i].push_str(t);
            }
            continue;
        }
        let Some(el) = ElementRef::wrap(no) else { continue };
        if let Some(k) = indice.get(&no.id()) {
            atual = Some(*k); // o cabeçalho em si não faz parte do texto
            continue;
        }
        let nome = el.value().name();
        if matches!(nome, "a" | "script" | "style" | "noscript")
            || sel!(".item, .itemMenu, #menu, #menuLateral").matches(&el)
        {
            continue;
        }
        let bloco = BLOCOS.contains(&nome);
        if bloco {
            if let Some(i) = atual {
                textos[i].push('\n');
            }
            pilha.push(Passo::Quebra);
        }
        pilha.extend(no.children().rev().map(Passo::Entra));
    }
    textos
        .iter()
        .map(|t| {
            let linhas: Vec<String> = t.split('\n').map(limpa).filter(|l| !l.is_empty()).collect();
            cortar(&linhas.join("\n"), MAX_DESCRICAO)
        })
        .collect()
}

/// O prazo da tarefa vem como "Inicia em 30/11/2026 às 0h 0 e finaliza em 30/11/2026 às 23h 59" e vira
/// "30/11/2026 às 00:00 até 30/11/2026 às 23:59".
fn descricao_item(txt: &str) -> Option<String> {
    if txt.is_empty() {
        return None;
    }
    let r = re!(
        r"(?i)^Inicia em (\d{2}/\d{2}/\d{4}) às (\d{1,2})h\s*(\d{1,2}) e finaliza em (\d{2}/\d{2}/\d{4}) às (\d{1,2})h\s*(\d{1,2})$"
    );
    Some(match r.captures(txt) {
        Some(p) => format!("{} às {:0>2}:{:0>2} até {} às {:0>2}:{:0>2}", &p[1], &p[2], &p[3], &p[4], &p[5], &p[6]),
        None => cortar(txt, 500),
    })
}

fn tipo_item(titulo: &str, href: &str, tem_arquivo: bool, eh_tarefa: bool) -> TipoItem {
    let video = re!(r"(?i)v[ií]deo").is_match(titulo);
    if eh_tarefa {
        TipoItem::Tarefa
    } else if tem_arquivo {
        TipoItem::Arquivo
    } else if re!(r"(?i)\(Link Externo\)").is_match(titulo) || re!(r"(?i)^https?://").is_match(href) {
        if video { TipoItem::Video } else { TipoItem::Link }
    } else if video {
        TipoItem::Video
    } else if re!(r"(?i)\.(pdf|docx?|pptx?|xlsx?|odt|ods|odp|zip|rar|7z|txt|csv|mp4|mov|webm|m4v|png|jpe?g|gif|webp)$")
        .is_match(titulo)
    {
        TipoItem::Arquivo
    } else {
        TipoItem::Outro
    }
}

fn item_do_link(a: ElementRef) -> Option<ItemTopico> {
    let bruto = texto(a);
    if bruto.is_empty() || re!(r"^v?\d+(\.\d+){2,}$").is_match(&bruto) {
        return None; // rodapé com a versão do SIGAA
    }
    let href = a.value().attr("href").unwrap_or_default();
    let onclick = a.value().attr("onclick").unwrap_or_default();
    let arquivo = id_arquivo(onclick);
    let externo = Url::parse(href)
        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| h != HOST_SIGAA));
    // o link da tarefa abre o envio no SIGAA, não baixa nada ("idEnviarMaterialTarefa")
    let eh_tarefa = onclick.contains("Tarefa") || a.value().attr("id").unwrap_or_default().contains("Tarefa");
    let tipo = tipo_item(&bruto, href, arquivo.is_some(), eh_tarefa);
    let desc = mais_proximo(a, sel!(".item"))
        .and_then(|i| i.select(sel!(".descricao-item")).next())
        .and_then(|d| descricao_item(&texto(d)));
    Some(ItemTopico {
        titulo: re!(r"(?i)\s*\(Link Externo\)\s*$").replace(&bruto, "").into_owned(),
        descricao: desc,
        url: externo.then(|| href.to_string()),
        arquivo: arquivo.filter(|_| tipo == TipoItem::Arquivo),
        tipo,
    })
}

/// Página inicial da turma: tópicos de aula, o texto do professor e os materiais de cada um. Não depende de classes
/// CSS: acha os cabeçalhos pelo texto e agrupa o que vem depois de cada um, em ordem de documento e tempo linear.
pub fn ler_conteudo(html: &str) -> Resultado<Vec<Topico>> {
    let doc: Html = carregar(html)?;
    let nos: Vec<No> = doc.tree.root().descendants().collect();
    let textos = textos_curtos(&nos);
    let casa: HashSet<NodeId> = textos
        .iter()
        .filter(|(_, t)| {
            let l = limpa(t);
            l.chars().count() <= MAX_TEXTO_CAB && cabecalho(&l).is_some()
        })
        .map(|(id, _)| *id)
        .collect();
    // o cabeçalho é o elemento mais de dentro que casa (não o div que o envolve), e nunca um link
    let todos: Vec<(usize, No)> = nos
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            casa.contains(&n.id())
                && !n.children().any(|f| casa.contains(&f.id()))
                && ElementRef::wrap(**n).is_some_and(|e| mais_proximo(e, sel!("a")).is_none())
        })
        .take(MAX_TOPICOS + 1) // um a mais: só marca onde o último tópico termina
        .map(|(i, n)| (i, *n))
        .collect();
    if todos.is_empty() {
        return Ok(vec![]);
    }
    let cabs: Vec<No> = todos.iter().map(|(_, n)| *n).collect();
    let descs = descricoes(&cabs);
    let mut topicos: Vec<Topico> = cabs
        .iter()
        .zip(descs)
        .take(MAX_TOPICOS)
        .filter_map(|(c, d)| {
            let (titulo, inicio, fim) = cabecalho(&limpa(&textos[&c.id()]))?;
            Some(Topico { titulo, inicio, fim, descricao: (!d.is_empty()).then_some(d), itens: vec![] })
        })
        .collect();

    let (mut k, mut total) = (0usize, 0usize); // k: quantos cabeçalhos já passaram
    for (pos, no) in nos.iter().enumerate() {
        let Some(a) = ElementRef::wrap(*no).filter(|e| e.value().name() == "a") else { continue };
        while k < todos.len() && todos[k].0 < pos {
            k += 1;
        }
        if k == 0 {
            continue; // antes do primeiro tópico
        }
        if k > topicos.len() || total >= MAX_ITENS {
            break;
        }
        if mais_proximo(a, sel!(".itemMenu, #menu, #menuLateral")).is_some()
            || a.select(sel!(".itemMenu")).next().is_some()
        {
            continue;
        }
        if let Some(item) = item_do_link(a) {
            topicos[k - 1].itens.push(item);
            total += 1;
        }
    }
    Ok(topicos)
}
