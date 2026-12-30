//! Acesso ao SIGAA em nome do aluno, direto do aparelho.
mod http;
mod sessao;

pub use http::{Cliente, Prazos, cliente_http, sigaa_no_ar};
pub use sessao::{Arquivo, Documento, Foto, Sessao, TipoDocumento};
