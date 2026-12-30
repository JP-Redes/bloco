//! O que vira notificação. Nenhum texto mostra nota.
use serde::{Deserialize, Serialize};
use sigaa::agenda::{Marcacao, data, dia_mes, iso, ler_prazo};
use sigaa::calculo::{faltas, faltas_restantes};
use sigaa::contrato::{Guardado, Lembrete, Pessoal, Preferencias};
use std::collections::BTreeMap;
use time::{Date, Duration};

/// Uma noite inteira de aula: com isto ou menos, uma ausência já pode reprovar.
pub const PERTO_DO_LIMITE: i64 = 4;
const DIAS_A_FRENTE: i64 = 60;

/// Faltas já avisadas por turma, para não repetir o mesmo aviso.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JaAvisado {
    pub faltas: BTreeMap<String, u32>,
}

/// Número estável para o Android trocar a notificação em vez de repetir.
fn id(s: &str) -> i32 {
    (s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) & 0x3fff_ffff) as i32
}

/// Um lembrete por dia com entrega, às 8 h, com o que ainda não foi marcado como feito.
pub fn entregas(g: &Guardado, p: &Pessoal, hoje: Date, minuto: u16) -> Vec<Lembrete> {
    let mut dias: BTreeMap<Date, Vec<String>> = BTreeMap::new();
    for t in g.dados.tarefas.iter().filter(|t| !p.feitas.contains(&t.id)) {
        if let Some((d, _)) = ler_prazo(&t.prazo) {
            dias.entry(d).or_default().push(format!("{} ({})", t.nome, t.turma));
        }
    }
    let da_marcacao = |m: &Marcacao| {
        let mut p = m.data.split('-');
        data(p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?)
    };
    for m in p.marcacoes.iter().filter(|m| !m.feito) {
        if let Some(d) = da_marcacao(m) {
            dias.entry(d).or_default().push(m.titulo.clone());
        }
    }
    let ate = hoje + Duration::days(DIAS_A_FRENTE);
    dias.into_iter()
        .filter(|(d, _)| *d <= ate && (*d > hoje || (*d == hoje && minuto < 8 * 60)))
        .map(|(d, l)| Lembrete {
            id: id(&iso(d)),
            quando: format!("{}T08:00", iso(d)),
            titulo: if l.len() == 1 {
                format!("Hoje, {}", dia_mes(d))
            } else {
                format!("{} para hoje, {}", l.len(), dia_mes(d))
            },
            texto: l.join("\n").chars().take(400).collect(),
        })
        .collect()
}

/// Compara a leitura nova com a anterior.
pub fn mudancas(antes: &Guardado, agora: &Guardado, pref: &Preferencias, ja: &mut JaAvisado) -> Vec<Lembrete> {
    let mut v = vec![];
    for t in agora.dados.turmas.iter().filter(|t| !t.encerrada) {
        if pref.avisar_sala
            && let Some(a) = antes.dados.turmas.iter().find(|a| a.id == t.id)
            && !a.local.is_empty()
            && !t.local.is_empty()
            && a.local != t.local
        {
            v.push(Lembrete {
                id: id(&format!("sala {}", t.id)),
                quando: String::new(),
                titulo: "Mudança de sala".into(),
                texto: format!("{}: agora em {} (antes, {}).", t.nome, t.local, a.local),
            });
        }
        let Some(d) = agora.detalhes.iter().find(|d| d.turma_id == t.id) else { continue };
        let (Some(n), Some(r)) = (faltas(t, Some(d)), faltas_restantes(t, d)) else { continue };
        if pref.avisar_faltas && n > 0 && r <= PERTO_DO_LIMITE && ja.faltas.get(&t.id).is_none_or(|x| n > *x) {
            ja.faltas.insert(t.id.clone(), n);
            v.push(Lembrete {
                id: id(&format!("faltas {}", t.id)),
                quando: String::new(),
                titulo: "Faltas perto do limite".into(),
                texto: match r {
                    ..0 => format!("{}: as faltas passaram do limite.", t.nome),
                    0 => format!("{}: você não pode mais faltar.", t.nome),
                    1 => format!("{}: resta 1 falta.", t.nome),
                    _ => format!("{}: restam {r} faltas.", t.nome),
                },
            });
        }
    }
    v
}
