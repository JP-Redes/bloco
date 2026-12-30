//! Textos e datas para a tela.
use sigaa::agenda::{data, dia_mes, dia_semana};
use sigaa::tipos::Turma;
use time::Date;

pub const DIAS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];
pub const NOMES: [&str; 7] = ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"];
pub const MESES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
/// Cores das matérias no protótipo.
const CORES: [&str; 6] = ["#b9e5a5", "#f2d06b", "#8fd3d1", "#c9b6f0", "#f4a98a", "#7ccf8b"];

pub fn cor(t: &Turma) -> &'static str {
    CORES[t.cor % CORES.len()]
}
pub fn cor_css(t: &Turma) -> String {
    format!("--c:{}", cor(t))
}
/// "—" quando o SIGAA não mostrou.
pub fn ou_traco(s: &str) -> String {
    if s.trim().is_empty() { "—".into() } else { s.into() }
}
/// "PROFESSOR EXEMPLO DA SILVA" -> "Professor Exemplo da Silva".
pub fn nome_proprio(n: &str) -> String {
    let p = |p: &str| {
        let m = p.to_lowercase();
        if ["da", "de", "do", "das", "dos", "e"].contains(&m.as_str()) { m } else { maiuscula(&m) }
    };
    n.split_whitespace().map(p).collect::<Vec<_>>().join(" ")
}
fn maiuscula(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
/// "APROVADO MÉDIA" -> "Aprovado média".
pub fn frase(s: &str) -> String {
    maiuscula(&s.to_lowercase())
}
pub fn inicial(nome: &str) -> String {
    nome.trim().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into())
}

/// Sigla de até 4 letras: "Serviços de Redes" -> "SR", "Cabeamento" -> "CAB", "Redes II" -> "RED2".
pub fn sigla(nome: &str) -> String {
    const FORA: [&str; 10] = ["de", "da", "do", "das", "dos", "e", "à", "a", "para", "com"];
    let mut p: Vec<String> = nome
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty() && !FORA.contains(&p.to_lowercase().as_str()))
        .map(|p| p.to_uppercase())
        .collect();
    let numero = p.last().and_then(|u| ["I", "II", "III", "IV", "V", "VI"].iter().position(|r| r == u));
    if numero.is_some() && p.len() > 1 {
        p.pop();
    }
    let base: String = match p.as_slice() {
        [so] => so.chars().take(3).collect(),
        v => v.iter().filter_map(|x| x.chars().next()).take(3).collect(),
    };
    numero.map(|n| format!("{base}{}", n + 1)).unwrap_or(base)
}

pub fn dia_por_extenso(d: Date) -> String {
    format!("{}, {} de {}", NOMES[dia_semana(d) as usize], d.day(), MESES[d.month() as usize - 1])
}
pub fn saudacao(minuto: u16) -> &'static str {
    match minuto {
        300..720 => "Bom dia",
        720..1080 => "Boa tarde",
        _ => "Boa noite",
    }
}
pub fn plural(n: i64, um: &str, varios: &str) -> String {
    format!("{n} {}", if n.abs() == 1 { um } else { varios })
}

fn local(segundos: i64) -> js_sys::Date {
    js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(segundos as f64 * 1000.0))
}
fn partes(d: &js_sys::Date) -> (Date, u16) {
    let dia = data(d.get_full_year() as i32, d.get_month() as u8 + 1, d.get_date() as u8).unwrap_or(Date::MIN);
    (dia, (d.get_hours() * 60 + d.get_minutes()) as u16)
}
/// Data e minuto do dia, na hora do aparelho.
pub fn agora() -> (Date, u16) {
    partes(&js_sys::Date::new_0())
}
pub fn segundos() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}
/// "hoje, 14:05" ou "18/11, 14:05".
pub fn quando(segundos: i64) -> String {
    let (d, m) = partes(&local(segundos));
    let h = format!("{:02}:{:02}", m / 60, m % 60);
    if d == agora().0 { format!("hoje, {h}") } else { format!("{}, {h}", dia_mes(d)) }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn siglas() {
        for (n, s) in [
            ("Fundamentos da Internet das Coisas – IoT", "FIC"),
            ("Cabeamento Estruturado", "CE"),
            ("Redes II", "RED2"),
            ("Desenvolvimento Web I", "DW1"),
            ("Ética", "ÉTI"),
            ("", ""),
        ] {
            assert_eq!(sigla(n), s, "{n}");
        }
    }
    #[test]
    fn nomes_e_saudacao() {
        assert_eq!(nome_proprio("PROFESSOR  EXEMPLO DA SILVA"), "Professor Exemplo da Silva");
        assert_eq!((frase("APROVADO"), inicial(" érica"), frase("")), ("Aprovado".into(), "É".into(), String::new()));
        assert_eq!(
            (saudacao(0), saudacao(300), saudacao(720), saudacao(1080)),
            ("Boa noite", "Bom dia", "Boa tarde", "Boa noite")
        );
        assert_eq!((plural(1, "falta", "faltas"), plural(0, "falta", "faltas")), ("1 falta".into(), "0 faltas".into()));
    }
}
