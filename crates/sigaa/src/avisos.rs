//! Avisos de manutenção escritos à mão em `avisos.json`, no repositório do projeto.
use crate::tipos::AvisoMural;
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/// Tamanho máximo aceito do arquivo.
pub const MAX_ARQUIVO: usize = 64 * 1024;

fn curto(v: &Value, max: usize) -> Option<String> {
    let s = v.as_str()?.trim();
    (!s.is_empty()).then(|| s.chars().take(max).collect())
}
fn data(v: &Value) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(v.as_str()?, &Rfc3339).ok()
}

/// Um objeto ou uma lista (até 5):
/// `{ "titulo", "texto", "previsao", "inicio", "fim", "bloquearLogin", "liberarQuandoVoltar" }`.
///
/// Sem `inicio`, já vale. Depois do `fim`, some. `bloquearLogin` só vale entre os dois. O aviso é para o SIGAA parado:
/// some quando o SIGAA é visto no ar (`no_ar_em`) depois do início, a menos que `liberarQuandoVoltar` seja `false`.
/// Sem `inicio`, conta a partir de `visto_em` (quando o app viu o aviso pela primeira vez).
/// JSON inválido ou campo errado: o aviso é ignorado.
pub fn ler_avisos(
    json: &str,
    agora: OffsetDateTime,
    no_ar_em: Option<OffsetDateTime>,
    visto_em: Option<OffsetDateTime>,
) -> Vec<AvisoMural> {
    if json.len() > MAX_ARQUIVO {
        return vec![];
    }
    let lista = match serde_json::from_str(json) {
        Ok(Value::Array(l)) => l,
        Ok(v @ Value::Object(_)) => vec![v],
        _ => return vec![],
    };
    lista
        .iter()
        .take(5)
        .filter_map(|a| {
            let (titulo, texto) = (curto(&a["titulo"], 80)?, curto(&a["texto"], 800)?);
            let (inicio, fim) = (data(&a["inicio"]), data(&a["fim"]));
            if fim.is_some_and(|f| agora >= f) {
                return None;
            }
            let solta = a["liberarQuandoVoltar"] != Value::Bool(false);
            if solta && no_ar_em.zip(inicio.or(visto_em)).is_some_and(|(n, d)| n >= d) {
                return None;
            }
            let ativo = inicio.is_none_or(|i| agora >= i);
            let txt = |d: Option<OffsetDateTime>| d.and_then(|d| d.format(&Rfc3339).ok());
            Some(AvisoMural {
                titulo,
                texto,
                previsao: curto(&a["previsao"], 80),
                inicio: txt(inicio),
                fim: txt(fim),
                ativo,
                bloqueia_login: ativo && a["bloquearLogin"] == Value::Bool(true),
            })
        })
        .collect()
}
