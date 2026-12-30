//! Leitura do SIGAA do IFC. Sem Android e sem interface: só tipos, regras e leitores.

pub mod agenda;
pub mod avisos;
pub mod calculo;
pub mod contrato;
pub mod erro;
pub mod tipos;

#[cfg(feature = "leitores")]
pub mod aulas;
#[cfg(feature = "cliente")]
pub mod cliente;
#[cfg(feature = "leitores")]
pub mod documentos;
#[cfg(feature = "leitores")]
pub mod horas;
#[cfg(feature = "leitores")]
pub mod html;
#[cfg(feature = "leitores")]
pub mod portal;
#[cfg(feature = "leitores")]
pub mod turma;

pub use erro::{Erro, Resultado, TipoErro};
