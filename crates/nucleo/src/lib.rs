//! Lógica do Bloco no aparelho: conta aberta, cópia local, arquivos, situação do SIGAA, atualização e avisos.
//! Não conhece Tauri nem Android; o que depende do aparelho entra pelo `Cofre`.
pub mod arquivos;
pub mod avisar;
mod disco;
mod github;
mod nucleo;

pub use github::{REPO, comparar_versoes, link_confiavel};
pub use nucleo::{Baixado, Cofre, Config, DocumentoPronto, Nucleo};
