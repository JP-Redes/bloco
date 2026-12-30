//! Nome, tipo e limpeza dos arquivos baixados.
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// Arquivo que ainda pode estar aberto em outro app não é apagado.
const VALIDADE: Duration = Duration::from_secs(3600);

const TIPOS: [(&str, &str); 21] = [
    ("pdf", "application/pdf"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("mp4", "video/mp4"),
    ("m4v", "video/mp4"),
    ("mov", "video/quicktime"),
    ("webm", "video/webm"),
    ("doc", "application/msword"),
    ("docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
    ("xls", "application/vnd.ms-excel"),
    ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
    ("ppt", "application/vnd.ms-powerpoint"),
    ("pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("zip", "application/zip"),
    ("txt", "text/plain"),
    ("csv", "text/csv"),
    ("rar", "application/vnd.rar"),
];

/// Extensão no fim do nome. "1. Introdução" e "Aula 1.2" não têm: o ponto ali é numeração.
fn extensao(nome: &str) -> Option<String> {
    let e = nome.trim().rsplit_once('.')?.1.to_ascii_lowercase();
    let letra = e.starts_with(|c: char| c.is_ascii_alphabetic()) || e == "7z" || e == "3gp";
    (letra && e.len() <= 5 && e.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(e)
}
fn tipo_da_extensao(e: &str) -> Option<&'static str> {
    TIPOS.iter().find(|(x, _)| *x == e).map(|(_, m)| *m)
}

/// Nome seguro para gravar e tipo do arquivo: pela extensão do título; sem ela, pelo tipo que o SIGAA mandou ou pela
/// extensão do nome original.
pub fn nome_e_tipo(titulo: &str, original: Option<&str>, mime: &str) -> (String, String) {
    let limpo: String = titulo
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || ".- ()_".contains(c) { c } else { '_' })
        .take(100)
        .collect();
    let mut nome = limpo.trim_matches(['.', ' ']).to_string();
    if nome.is_empty() {
        nome = "arquivo".into();
    }
    if let Some(e) = extensao(&nome) {
        let m = tipo_da_extensao(&e).map(String::from).unwrap_or_else(|| mime.to_string());
        return (nome, m);
    }
    let generico = mime.is_empty() || mime == "application/octet-stream";
    let ext = if generico {
        original.and_then(extensao)
    } else {
        TIPOS.iter().find(|(_, m)| *m == mime).map(|(e, _)| e.to_string())
    };
    match ext {
        Some(e) => {
            let m = tipo_da_extensao(&e).unwrap_or("application/octet-stream").to_string();
            (format!("{nome}.{e}"), if generico { m } else { mime.into() })
        }
        None => (nome, if mime.is_empty() { "application/octet-stream".into() } else { mime.into() }),
    }
}

/// Apaga o que o app baixou. Sem `tudo`, só o que tem mais de uma hora.
pub fn limpar(pasta: &Path, tudo: bool) {
    if tudo {
        let _ = fs::remove_dir_all(pasta);
        return;
    }
    for e in fs::read_dir(pasta).into_iter().flatten().flatten() {
        let velho = e
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| SystemTime::now().duration_since(t).unwrap_or_default() > VALIDADE)
            .unwrap_or(true);
        if velho {
            // cada arquivo fica numa subpasta própria, para o nome original aparecer ao compartilhar
            let _ = if e.path().is_dir() { fs::remove_dir_all(e.path()) } else { fs::remove_file(e.path()) };
        }
    }
}
