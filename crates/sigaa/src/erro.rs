use serde::{Deserialize, Serialize};
use std::fmt;

/// O que aconteceu, para o app decidir o que fazer (voltar ao login, mostrar o mural, tentar de novo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TipoErro {
    Credenciais,
    SessaoExpirada,
    ForaDoAr,
    SemInternet,
    Demorou,
    /// A página chegou, mas não tem o formato conhecido.
    Formato,
    NaoEncontrado,
    Cancelado,
    Outro,
}

/// Erro com mensagem que pode ser mostrada ao aluno. Nunca leva senha, cookie nem HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Erro {
    pub tipo: TipoErro,
    pub mensagem: String,
}

pub type Resultado<T> = Result<T, Erro>;

impl Erro {
    pub fn novo(tipo: TipoErro, mensagem: impl Into<String>) -> Self {
        Self { tipo, mensagem: mensagem.into() }
    }
    pub fn formato() -> Self {
        Self::novo(TipoErro::Formato, "O SIGAA devolveu uma página em formato inesperado.")
    }
    pub fn fora_do_ar() -> Self {
        Self::novo(TipoErro::ForaDoAr, "O SIGAA está fora do ar ou em manutenção. Tente de novo mais tarde.")
    }
    pub fn sessao_expirada() -> Self {
        Self::novo(TipoErro::SessaoExpirada, "Sessão expirada. Entre novamente.")
    }
    pub fn nao_encontrado(mensagem: impl Into<String>) -> Self {
        Self::novo(TipoErro::NaoEncontrado, mensagem)
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.mensagem)
    }
}
impl std::error::Error for Erro {}
