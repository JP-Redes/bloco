//! Funções usadas por todos os leitores.
use crate::erro::{Erro, Resultado};
use ego_tree::NodeId;
use html5ever::tendril::TendrilSink;
use regex::Regex;
use scraper::{ElementRef, Html, HtmlTreeSink, Selector};
use std::collections::HashMap;
use url::Url;

pub const BASE: &str = "https://sig.ifc.edu.br";
pub const HOST_SIGAA: &str = "sig.ifc.edu.br";

/// Uma página real do SIGAA tem algumas dezenas de níveis de tag dentro de tag.
pub const MAX_PROFUNDIDADE: usize = 500;

/// Aqui `\d` é só de 0 a 9. Na `regex` ele aceita algarismos de qualquer alfabeto, que ocupam mais de um byte e não
/// viram número: um título com eles derrubaria quem corta ou converte o texto.
macro_rules! re {
    ($e:expr) => {{
        static R: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(&$e.replace(r"\d", "[0-9]")).unwrap());
        &*R
    }};
}
macro_rules! sel {
    ($e:expr) => {{
        static S: std::sync::LazyLock<scraper::Selector> =
            std::sync::LazyLock::new(|| scraper::Selector::parse($e).unwrap());
        &*S
    }};
}
pub(crate) use {re, sel};

/// Junta espaços e quebras de linha num espaço só.
pub fn limpa(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for p in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(p);
    }
    out
}

/// Quanto da página é lido entre uma conferência e outra.
const PEDACO: usize = 4096;

/// Monta a árvore e recusa páginas aninhadas demais. Use sempre esta, nunca `Html::parse_document`.
///
/// O custo de montar cresce com o quadrado da profundidade, e contar tags no texto não diz a profundidade de verdade
/// (`<div></i>` repetido parece raso). Por isso a página é montada aos pedaços, e a árvore é conferida em cada um.
pub fn carregar(html: &str) -> Resultado<Html> {
    let vazia = HtmlTreeSink::new(Html::new_document());
    let mut leitor = html5ever::driver::parse_document(vazia, Default::default());
    let mut niveis: HashMap<NodeId, usize> = HashMap::new();
    let (mut ini, mut vistos) = (0, 0);
    while ini < html.len() {
        let mut fim = (ini + PEDACO).min(html.len());
        while !html.is_char_boundary(fim) {
            fim += 1;
        }
        leitor.process(html[ini..fim].into());
        ini = fim;

        let doc = leitor.tokenizer.sink.sink.0.borrow();
        let total = doc.tree.nodes().len();
        // cada nó vem de pelo menos um byte; muito mais nós que bytes é formatação aberta sendo repetida
        if total > ini + 1000 {
            return Err(Erro::formato());
        }
        for no in doc.tree.nodes().rev().take(total - vistos) {
            let mut caminho = vec![];
            let mut x = Some(no);
            let base = loop {
                let Some(y) = x else { break 0 };
                if let Some(n) = niveis.get(&y.id()) {
                    break n + 1;
                }
                caminho.push(y.id());
                x = y.parent();
            };
            if base + caminho.len() > MAX_PROFUNDIDADE + 1 {
                return Err(Erro::formato());
            }
            niveis.extend(caminho.into_iter().rev().enumerate().map(|(i, id)| (id, base + i)));
        }
        vistos = total;
    }
    let doc = leitor.finish();
    // conferência final: a montagem pode mudar um nó de lugar depois de visto
    let mut pilha = vec![(doc.tree.root(), 0usize)];
    while let Some((no, d)) = pilha.pop() {
        if d > MAX_PROFUNDIDADE {
            return Err(Erro::formato());
        }
        pilha.extend(no.children().map(|f| (f, d + 1)));
    }
    Ok(doc)
}

pub fn texto(el: ElementRef) -> String {
    limpa(&el.text().collect::<String>())
}

/// Texto da página inteira, com os espaços juntos.
pub fn texto_da_pagina(doc: &Html) -> String {
    doc.select(sel!("body")).next().map(texto).unwrap_or_default()
}

/// Filhos diretos com uma destas tags.
pub fn filhos<'a>(el: ElementRef<'a>, tags: &'static [&'static str]) -> Vec<ElementRef<'a>> {
    el.child_elements().filter(|f| tags.contains(&f.value().name())).collect()
}

/// O próprio elemento ou o ancestral mais próximo que casa com o seletor.
pub fn mais_proximo<'a>(el: ElementRef<'a>, s: &Selector) -> Option<ElementRef<'a>> {
    std::iter::once(el).chain(el.ancestors().filter_map(ElementRef::wrap)).find(|e| s.matches(e))
}

/// Primeiro irmão seguinte, se for desta tag.
pub fn proximo_irmao<'a>(el: ElementRef<'a>, tag: &str) -> Option<ElementRef<'a>> {
    el.next_siblings().find_map(ElementRef::wrap).filter(|e| e.value().name() == tag)
}

/// Primeiro grupo da regex, com os espaços juntos; vazio se não casar.
pub fn pega(txt: &str, re: &Regex) -> String {
    re.captures(txt).and_then(|c| c.get(1)).map(|m| limpa(m.as_str())).unwrap_or_default()
}

/// Corta em `max` caracteres, com reticências.
pub fn cortar(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    let c: String = t.chars().take(max - 1).collect();
    format!("{}…", c.trim_end())
}

/// O SIGAA mistura UTF-8 e ISO-8859-1, e nem sempre o cabeçalho diz a verdade: tenta UTF-8 estrito e, se falhar,
/// Windows-1252. Texto acentuado em ISO-8859-1 quase nunca é UTF-8 válido.
pub fn decodificar(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned(),
    }
}

/// Endereço para onde o cliente pode ir: só a origem do SIGAA. `http://` do mesmo host vira `https://`, para cookies
/// e senha nunca saírem sem criptografia.
pub fn url_do_sigaa(url: &str, base: &str) -> Option<Url> {
    let b = Url::parse(base).ok()?;
    let mut u = b.join(url).ok()?;
    if u.scheme() == "http" && b.scheme() == "https" {
        u.set_scheme("https").ok()?;
    }
    (u.origin() == b.origin() && u.username().is_empty() && u.password().is_none()).then_some(u)
}
