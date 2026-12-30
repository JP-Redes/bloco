//! Hora de cada aula, lida da grade do Atestado de Matrícula.
//!
//! O formato é o conhecido de outras instituições que usam o SIGAA e **ainda não foi confirmado no IFC**. Por isso a
//! grade só vale se bater com os horários das turmas do aluno; na dúvida, o app fica sem hora em vez de errar.
use crate::agenda::{HoraAula, minutos};
use crate::erro::Resultado;
use crate::html::{carregar, filhos, re, sel, texto};
use crate::tipos::{Turma, Turno};

pub fn ler_horas(html: &str, turmas: &[Turma]) -> Resultado<Option<Vec<HoraAula>>> {
    let doc = carregar(html)?;
    if let Some(h) = pelos_ids(&doc) {
        return Ok(Some(h));
    }
    for t in doc.select(sel!("table")) {
        // (hora, dias com aula): [hora, segunda … sábado], com ou sem domingo antes
        let mut linhas: Vec<(HoraAula, Vec<bool>)> = vec![];
        let mut anterior: Option<(Turno, u8, u16)> = None;
        for tr in t.select(sel!("tr")) {
            let c: Vec<String> = filhos(tr, &["td", "th"]).into_iter().map(texto).collect();
            let Some(h) = c.first().and_then(|x| re!(r"^(\d{2}:\d{2})\s*(?:-|–|às|a)\s*(\d{2}:\d{2})$").captures(x))
            else {
                continue;
            };
            let dias = match c.len() {
                7 => &c[1..],
                8 => &c[2..],
                _ => continue,
            };
            let (Some(ini), Some(fim)) = (minutos(&h[1]), minutos(&h[2])) else { continue };
            if fim <= ini {
                return Ok(None);
            }
            let turno = if ini < 12 * 60 {
                Turno::Manha
            } else if ini < 18 * 60 {
                Turno::Tarde
            } else {
                Turno::Noite
            };
            let aula = match anterior {
                Some((_, _, i)) if ini <= i => return Ok(None), // fora de ordem
                Some((t, a, _)) if t == turno => a + 1,
                _ => 1,
            };
            anterior = Some((turno, aula, ini));
            let ocupado = dias.iter().map(|x| re!(r"[A-Za-z0-9]").is_match(x)).collect();
            linhas.push((HoraAula { turno, aula, inicio: h[1].into(), fim: h[2].into() }, ocupado));
        }
        if !linhas.is_empty() && confere(&linhas, turmas) {
            return Ok(Some(linhas.into_iter().map(|(h, _)| h).collect()));
        }
    }
    Ok(None)
}

/// Grade em que cada célula tem o código como id ("3N1"): a própria página diz qual aula é cada hora.
fn pelos_ids(doc: &scraper::Html) -> Option<Vec<HoraAula>> {
    let mut v: Vec<HoraAula> = vec![];
    for tr in doc.select(sel!("tr")) {
        let primeira = filhos(tr, &["td", "th"]).into_iter().next().map(texto).unwrap_or_default();
        let Some(h) = re!(r"^(\d{2}:\d{2})\s*(?:-|–|às|a)\s*(\d{2}:\d{2})$").captures(&primeira) else { continue };
        let ids = tr.select(sel!("[id]")).filter_map(|e| e.value().attr("id"));
        let Some(c) = ids.filter_map(|i| re!(r"^[2-7]([MTN])([1-9])$").captures(i)).next() else { continue };
        let turno = match &c[1] {
            "M" => Turno::Manha,
            "T" => Turno::Tarde,
            _ => Turno::Noite,
        };
        let nova = HoraAula { turno, aula: c[2].parse().ok()?, inicio: h[1].into(), fim: h[2].into() };
        if minutos(&nova.inicio)? >= minutos(&nova.fim)? || v.iter().any(|x| x.turno == turno && x.aula == nova.aula) {
            return None;
        }
        v.push(nova);
    }
    (!v.is_empty()).then_some(v)
}

/// Toda aula das turmas precisa estar ocupada na grade, na linha e no dia certos.
fn confere(linhas: &[(HoraAula, Vec<bool>)], turmas: &[Turma]) -> bool {
    let mut vistas = 0;
    for h in turmas.iter().flat_map(|t| &t.horarios) {
        for (d, a) in h.dias.iter().flat_map(|d| h.aulas.iter().map(move |a| (*d, *a))) {
            let linha = linhas.iter().find(|(x, _)| x.turno == h.turno && x.aula == a);
            if !linha.is_some_and(|(_, dias)| dias[d as usize - 1]) {
                return false;
            }
            vistas += 1;
        }
    }
    vistas > 0
}
