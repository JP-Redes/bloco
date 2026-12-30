//! Funções usadas por todos os leitores.
use crate::erro::{Erro, Resultado};
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;
use url::Url;

pub const BASE: &str = "https://sig.ifc.edu.br";
pub const HOST_SIGAA: &str = "sig.ifc.edu.br";

/// Uma página real do SIGAA tem algumas dezenas de níveis de tag dentro de tag.
pub const MAX_PROFUNDIDADE: usize = 500;

macro_rules! re {
    ($e:expr) => {{
        static R: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($e).unwrap());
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

/// Página aninhada demais deixa a montagem da árvore quadrática. Esta contagem simples das tags que sempre fecham
/// barra o caso absurdo antes de montar qualquer coisa.
fn aninhamento_absurdo(html: &str) -> bool {
    static TAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)<(/?)(?:div|span|table|section|ul|ol|blockquote|center|fieldset|form|font|b|i|a)\b").unwrap()
    });
    let mut n = 0usize;
    for c in TAG.captures_iter(html) {
        if c[1].is_empty() {
            n += 1;
            if n > MAX_PROFUNDIDADE * 4 {
                return true;
            }
        } else {
            n = n.saturating_sub(1);
        }
    }
    false
}

/// Monta a árvore e recusa páginas aninhadas demais. Use sempre esta, nunca `Html::parse_document`.
pub fn carregar(html: &str) -> Resultado<Html> {
    if aninhamento_absurdo(html) {
        return Err(Erro::formato());
    }
    let doc = Html::parse_document(html);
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
