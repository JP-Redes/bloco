//! Faltas e notas. Sem dado lançado, a resposta é `None`: o app não inventa número.
use crate::tipos::{Avaliacoes, DetalheTurma, Turma};

/// "9,1" -> 9.1.
pub fn numero(v: &str) -> Option<f64> {
    let n: f64 = v.trim().replace(',', ".").parse().ok()?;
    n.is_finite().then_some(n)
}
/// 8.25, 1 -> "8,3".
pub fn br(n: f64, casas: usize) -> String {
    let f = 10f64.powi(casas as i32);
    // o empurrão evita que 8,25 vire 8,2 por causa da representação binária
    format!("{:.casas$}", ((n * f) + 1e-9).round() / f).replace('.', ",")
}

/// Faltas da turma: pela soma dos dias lançados ou, sem a frequência, pelo relatório de notas.
pub fn faltas(t: &Turma, d: Option<&DetalheTurma>) -> Option<u32> {
    match d.and_then(|d| d.frequencia.as_ref()) {
        Some(f) => Some(f.dias.iter().map(|x| x.faltas).sum()),
        None => t.notas.as_ref().and_then(|n| n.faltas.trim().parse().ok()),
    }
}
/// Aulas previstas pela carga horária.
pub fn aulas_previstas(d: &DetalheTurma) -> Option<u32> {
    d.frequencia.as_ref()?.aulas_ch.parse().ok().filter(|n| *n > 0)
}
/// 25% da carga horária, arredondado para baixo.
pub fn limite_faltas(d: &DetalheTurma) -> Option<u32> {
    Some(aulas_previstas(d)? / 4)
}
/// Faltas que ainda cabem; negativo: já passou do limite.
pub fn faltas_restantes(t: &Turma, d: &DetalheTurma) -> Option<i64> {
    Some(limite_faltas(d)? as i64 - faltas(t, Some(d))? as i64)
}
pub fn presenca(d: &DetalheTurma) -> Option<f64> {
    numero(&d.frequencia.as_ref()?.pct_ch)
}

pub fn notas_lancadas(a: &Avaliacoes) -> Vec<f64> {
    [&a.av1, &a.av2, &a.av3].into_iter().filter_map(|v| numero(v)).collect()
}
pub fn media(ns: &[f64]) -> Option<f64> {
    (!ns.is_empty()).then(|| ns.iter().sum::<f64>() / ns.len() as f64)
}
/// Resultado final do SIGAA ou, antes dele, a média das avaliações já lançadas.
pub fn media_da_turma(t: &Turma, d: Option<&DetalheTurma>) -> Option<f64> {
    t.notas.as_ref().and_then(|n| numero(&n.resultado)).or_else(|| media(&notas_lancadas(d?.avaliacoes.as_ref()?)))
}

pub const MEDIA_MINIMA: f64 = 7.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Necessaria {
    /// Já está garantida, mesmo com zero.
    Garantida,
    Nota(f64),
    /// Nem com 10 nesta avaliação.
    Impossivel,
}
/// Quanto falta na próxima avaliação para a média ser 7,0, com todas valendo o mesmo. A nota é arredondada para cima.
pub fn nota_necessaria(lancadas: &[f64]) -> Necessaria {
    let n = MEDIA_MINIMA * (lancadas.len() + 1) as f64 - lancadas.iter().sum::<f64>();
    let n = ((n * 10.0) - 1e-9).ceil() / 10.0;
    if n <= 0.0 {
        Necessaria::Garantida
    } else if n > 10.0 {
        Necessaria::Impossivel
    } else {
        Necessaria::Nota(n)
    }
}
pub fn media_com(lancadas: &[f64], nota: f64) -> f64 {
    (lancadas.iter().sum::<f64>() + nota) / (lancadas.len() + 1) as f64
}
