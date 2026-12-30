//! Arquivos na pasta privada do app.
use serde::{Serialize, de::DeserializeOwned};
use sigaa::erro::{Erro, Resultado, TipoErro};
use std::fs;
use std::path::Path;

/// `None`: não existe ou está estragado (o app segue sem ele).
pub fn ler<T: DeserializeOwned>(p: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}
fn falha() -> Erro {
    Erro::novo(TipoErro::Outro, "Não foi possível salvar no aparelho.")
}
pub fn gravar<T: Serialize>(p: &Path, v: &T) -> Resultado<()> {
    gravar_bytes(p, &serde_json::to_vec(v).map_err(|_| falha())?)
}
/// Grava num arquivo ao lado e troca: se o app morrer no meio, o antigo continua inteiro.
pub fn gravar_bytes(p: &Path, v: &[u8]) -> Resultado<()> {
    let tmp = p.with_extension("tmp");
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|_| falha())?;
    }
    fs::write(&tmp, v).map_err(|_| falha())?;
    fs::rename(&tmp, p).map_err(|_| falha())
}
pub fn apagar(p: &Path) {
    let _ = fs::remove_file(p);
    let _ = fs::remove_file(p.with_extension("tmp"));
}
