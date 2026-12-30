//! Versão nova e avisos de manutenção, lidos do repositório público do projeto. Nada do aluno é enviado.
use reqwest::{Client, redirect::Policy};
use serde_json::Value;
use sigaa::contrato::Atualizacao;
use sigaa::erro::{Erro, Resultado, TipoErro};
use std::cmp::Ordering;
use std::sync::Arc;
use std::time::Duration;

pub const REPO: &str = "JP-Redes/bloco";
const MAX: usize = 64 * 1024;

/// Segue redirecionamento só dentro do GitHub (o download de Release passa por outro endereço dele).
pub fn cliente() -> Resultado<Client> {
    let falha = || Erro::novo(TipoErro::Outro, "Não foi possível preparar a conexão segura.");
    #[allow(deprecated)]
    let provedor = rustls::crypto::ring::default_provider();
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provedor))
        .with_safe_default_protocol_versions()
        .map_err(|_| falha())?
        .with_root_certificates(rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() })
        .with_no_client_auth();
    Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .user_agent("bloco-app")
        .timeout(Duration::from_secs(10))
        .redirect(Policy::custom(|t| {
            let ok = t.url().host_str().is_some_and(|h| h == "github.com" || h.ends_with(".githubusercontent.com"));
            if ok && t.previous().len() < 5 { t.follow() } else { t.stop() }
        }))
        .build()
        .map_err(|_| falha())
}

pub async fn texto(http: &Client, url: &str) -> Option<String> {
    let mut r = http.get(url).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let mut b = vec![];
    while let Some(p) = r.chunk().await.ok()? {
        if b.len() + p.len() > MAX {
            return None;
        }
        b.extend_from_slice(&p);
    }
    String::from_utf8(b).ok()
}

fn partes(v: &str) -> [u64; 3] {
    let mut p = v.trim_start_matches(['v', 'V']).split('.').map(|x| x.parse().unwrap_or(0));
    [0; 3].map(|_: u64| p.next().unwrap_or(0))
}
/// "0.10.1" > "0.9.3".
pub fn comparar_versoes(a: &str, b: &str) -> Ordering {
    partes(a).cmp(&partes(b))
}
fn versao_valida(v: &str) -> bool {
    let p: Vec<&str> = v.split('.').collect();
    p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.len() < 6 && x.bytes().all(|b| b.is_ascii_digit()))
}
/// Só as Releases deste repositório, nunca um endereço qualquer vindo da rede.
pub fn link_confiavel(u: &str) -> bool {
    let base = format!("https://github.com/{REPO}/releases/");
    u.strip_prefix(&base)
        .is_some_and(|r| !r.contains("..") && r.bytes().all(|b| b.is_ascii_alphanumeric() || b"/.-_".contains(&b)))
}

/// `versao.json`: `{ "versao": "0.2.0", "apk": "https://github.com/…", "notas": ["…"] }`.
pub fn ler_versao(json: &str) -> Option<Atualizacao> {
    let j: Value = serde_json::from_str(json).ok()?;
    let versao = j["versao"].as_str()?.trim_start_matches('v').to_string();
    if !versao_valida(&versao) {
        return None;
    }
    let url = j["apk"].as_str().filter(|u| link_confiavel(u)).map(String::from);
    let notas = j["notas"].as_array().into_iter().flatten().filter_map(|n| n.as_str());
    Some(Atualizacao {
        url: url.unwrap_or_else(|| format!("https://github.com/{REPO}/releases/tag/v{versao}")),
        notas: notas
            .map(|n| n.trim().chars().take(300).collect::<String>())
            .filter(|n| !n.is_empty())
            .take(6)
            .collect(),
        versao,
    })
}
