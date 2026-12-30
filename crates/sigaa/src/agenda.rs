//! Datas, aulas do dia e marcações do aluno. Sem relógio: quem chama passa a data.
use crate::tipos::{Horario, Tarefa, Turma, Turno};
use serde::{Deserialize, Serialize};
use time::{Date, Duration, Month, Time};

/// Dia da semana como nos horários: 0 = domingo, 1 = segunda … 6 = sábado.
pub fn dia_semana(d: Date) -> u8 {
    d.weekday().number_days_from_sunday()
}
pub fn segunda_da_semana(d: Date) -> Date {
    d - Duration::days(d.weekday().number_days_from_monday() as i64)
}
pub fn primeiro_do_mes(d: Date) -> Date {
    d - Duration::days(d.day() as i64 - 1)
}
/// Dia 1 do mês que fica a `passos` meses de `d`.
pub fn outro_mes(d: Date, passos: i32) -> Date {
    let n = d.year() * 12 + d.month() as i32 - 1 + passos;
    data(n.div_euclid(12), n.rem_euclid(12) as u8 + 1, 1).unwrap_or(d)
}
/// Semanas inteiras, de segunda a domingo, que cobrem o mês.
pub fn semanas_do_mes(d: Date) -> Vec<Date> {
    let ini = segunda_da_semana(primeiro_do_mes(d));
    let fim = segunda_da_semana(outro_mes(d, 1) - Duration::days(1)) + Duration::days(6);
    (0..=(fim - ini).whole_days()).map(|i| ini + Duration::days(i)).collect()
}

pub fn data(ano: i32, mes: u8, dia: u8) -> Option<Date> {
    Date::from_calendar_date(ano, Month::try_from(mes).ok()?, dia).ok()
}
pub use time::Date as Data;
/// Data e minuto do dia para um instante (segundos desde 1970), com o fuso em horas.
pub fn data_local(segundos: i64, fuso: i8) -> (Date, u16) {
    let t = time::OffsetDateTime::from_unix_timestamp(segundos + fuso as i64 * 3600)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    (t.date(), t.hour() as u16 * 60 + t.minute() as u16)
}
/// "2026-11-18".
pub fn iso(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month() as u8, d.day())
}
pub fn de_iso(s: &str) -> Option<Date> {
    let mut p = s.split('-');
    let r = data(p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?)?;
    (p.next().is_none() && iso(r) == s).then_some(r)
}
/// "18/11".
pub fn dia_mes(d: Date) -> String {
    format!("{:02}/{:02}", d.day(), d.month() as u8)
}

/// "03/08" -> (mês, dia), que se comparam em ordem de calendário.
fn mes_dia(s: &str) -> Option<(u8, u8)> {
    let (d, m) = s.trim().split_once('/')?;
    let r = (m.parse().ok()?, d.parse().ok()?);
    data(2024, r.0, r.1).map(|_| r)
}

/// A turma tem aula nesta data? Fora do período ("03/08 – 18/12", sem ano) não tem. Sem período conhecido, vale
/// qualquer data. Período que vira o ano (01/12 – 28/02) também funciona.
pub fn no_periodo(periodo: &str, d: Date) -> bool {
    let Some((ini, fim)) = periodo.split_once('–').and_then(|(a, b)| Some((mes_dia(a)?, mes_dia(b)?))) else {
        return true;
    };
    let x = (d.month() as u8, d.day());
    if ini <= fim { x >= ini && x <= fim } else { x >= ini || x <= fim }
}

/// Uma aula do dia: a turma e a posição no turno (N1, N2…).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Vaga {
    pub turno: Turno,
    pub aula: u8,
}

/// Aulas desta turma na data, em ordem.
pub fn vagas_no_dia(t: &Turma, d: Date) -> Vec<Vaga> {
    if t.encerrada || !no_periodo(&t.periodo, d) {
        return vec![];
    }
    let hoje = dia_semana(d);
    let mut v: Vec<Vaga> = t
        .horarios
        .iter()
        .filter(|h: &&Horario| h.dias.contains(&hoje))
        .flat_map(|h| h.aulas.iter().map(|a| Vaga { turno: h.turno, aula: *a }))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Todas as aulas da data, em ordem. Duas turmas na mesma vaga aparecem as duas.
pub fn aulas_do_dia(turmas: &[Turma], d: Date) -> Vec<(Vaga, &Turma)> {
    let mut v: Vec<(Vaga, &Turma)> =
        turmas.iter().flat_map(|t| vagas_no_dia(t, d).into_iter().map(move |x| (x, t))).collect();
    v.sort_by_key(|(x, _)| *x);
    v
}

/// Hora de início e fim de cada aula. Vem do SIGAA ou da tabela do aluno; sem ela o app mostra só turno e ordem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoraAula {
    pub turno: Turno,
    pub aula: u8,
    /// "19:00".
    pub inicio: String,
    pub fim: String,
}

pub fn minutos(h: &str) -> Option<u16> {
    let (h, m) = h.split_once(':')?;
    let t = Time::from_hms(h.parse().ok()?, m.parse().ok()?, 0).ok()?;
    Some(t.hour() as u16 * 60 + t.minute() as u16)
}
pub fn hora_da_vaga(tabela: &[HoraAula], v: Vaga) -> Option<&HoraAula> {
    tabela.iter().find(|h| h.turno == v.turno && h.aula == v.aula)
}

/// Aula acontecendo agora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agora<'a> {
    pub turma: &'a Turma,
    pub vaga: Vaga,
    pub passados: u16,
    pub duracao: u16,
}
pub fn aula_agora<'a>(turmas: &'a [Turma], tabela: &[HoraAula], d: Date, minuto: u16) -> Option<Agora<'a>> {
    aulas_do_dia(turmas, d).into_iter().find_map(|(vaga, turma)| {
        let h = hora_da_vaga(tabela, vaga)?;
        let (a, b) = (minutos(&h.inicio)?, minutos(&h.fim)?);
        (a..b).contains(&minuto).then(|| Agora { turma, vaga, passados: minuto - a, duracao: b - a })
    })
}

/// Prazo como o SIGAA escreve: "30/11/2026 23:59" ou "01/12/2026".
pub fn ler_prazo(prazo: &str) -> Option<(Date, Option<u16>)> {
    let mut p = prazo.split_whitespace();
    let mut n = p.next()?.split('/');
    let (d, m, a) = (n.next()?.parse().ok()?, n.next()?.parse().ok()?, n.next()?.parse().ok()?);
    Some((data(a, m, d)?, p.next().and_then(minutos)))
}
/// "30/11 23:59".
pub fn prazo_curto(prazo: &str) -> String {
    match ler_prazo(prazo) {
        Some((d, _)) => [dia_mes(d)]
            .into_iter()
            .chain(prazo.split_whitespace().skip(1).map(String::from))
            .collect::<Vec<_>>()
            .join(" "),
        None => prazo.to_string(),
    }
}
pub fn prazos_do_dia(tarefas: &[Tarefa], d: Date) -> Vec<&Tarefa> {
    tarefas.iter().filter(|t| ler_prazo(&t.prazo).is_some_and(|(x, _)| x == d)).collect()
}
/// O prazo já passou? Sem hora, vale até o fim do dia. Prazo que não dá para ler nunca é dado como vencido.
pub fn vencido(prazo: &str, d: Date, minuto: u16) -> bool {
    ler_prazo(prazo).is_some_and(|(x, h)| x < d || (x == d && h.is_some_and(|h| h < minuto)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoMarcacao {
    #[default]
    Lembrete,
    Prova,
    Trabalho,
    Outro,
}
impl TipoMarcacao {
    pub const TODOS: [Self; 4] = [Self::Lembrete, Self::Prova, Self::Trabalho, Self::Outro];
    pub fn nome(self) -> &'static str {
        match self {
            Self::Lembrete => "Lembrete",
            Self::Prova => "Prova",
            Self::Trabalho => "Trabalho",
            Self::Outro => "Outro",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marcacao {
    pub id: String,
    pub titulo: String,
    /// "2026-11-18".
    pub data: String,
    #[serde(default)]
    pub hora: Option<String>,
    #[serde(default)]
    pub tipo: TipoMarcacao,
    #[serde(default)]
    pub turma_id: Option<String>,
    #[serde(default)]
    pub feito: bool,
}

pub const MAX_MARCACOES: usize = 500;

pub fn hora_valida(h: &str) -> bool {
    h.len() == 5 && h.is_ascii() && minutos(h).is_some()
}

/// Descarta o que não tem o formato esperado e corta textos longos.
pub fn sanear(lista: Vec<Marcacao>) -> Vec<Marcacao> {
    lista
        .into_iter()
        .filter_map(|mut m| {
            m.titulo = m.titulo.trim().chars().take(120).collect();
            m.hora = m.hora.filter(|h| hora_valida(h));
            (!m.titulo.is_empty() && !m.id.is_empty() && m.id.len() <= 40 && de_iso(&m.data).is_some()).then_some(m)
        })
        .take(MAX_MARCACOES)
        .collect()
}
/// Por data e hora; no mesmo dia, sem hora fica por último.
pub fn ordenar(lista: &mut [Marcacao]) {
    let chave = |m: &Marcacao| (m.data.clone(), m.hora.clone().unwrap_or_else(|| "99:99".into()), m.titulo.clone());
    lista.sort_by_key(chave);
}
