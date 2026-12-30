//! Portal do discente, relatório de notas e "Ver turmas anteriores".
use crate::erro::Resultado;
use crate::html::{carregar, filhos, limpa, pega, re, sel, texto, texto_da_pagina};
use crate::tipos::*;
use crate::turma::ler_foto;
use scraper::{ElementRef, Html};
use std::collections::{HashMap, HashSet};

/// Quantas cores a paleta do app tem.
pub const CORES: usize = 6;
const DIAS: [&str; 6] = ["Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

/// Para comparar nomes de turma: sem diferença de caixa nem de espaços.
pub fn chave(s: &str) -> String {
    limpa(s).to_uppercase()
}

fn sem_acento(c: char) -> char {
    match c {
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ç' => 'C',
        'Ñ' => 'N',
        _ => c,
    }
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in chave(s).chars().map(sem_acento) {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Id curto, legível e único na lista: repetido ganha "-t2", "-t3"…
fn id_unico(base: &str, usados: &mut HashSet<String>) -> String {
    let b = if base.is_empty() { "turma" } else { &base[..base.len().min(74)] }; // slug é ASCII
    let mut id = b.to_string();
    let mut k = 2;
    while !usados.insert(id.clone()) {
        id = format!("{b}-t{k}");
        k += 1;
    }
    id
}

/// "INTRODUÇÃO À PROGRAMAÇÃO II" -> "Introdução à Programação II".
pub fn titulo(s: &str) -> String {
    let limpo = limpa(s).to_lowercase();
    let mut out = String::with_capacity(limpo.len());
    let mut inicio = true;
    for c in limpo.chars() {
        if inicio {
            out.extend(c.to_uppercase())
        } else {
            out.push(c)
        }
        inicio = c == ' ' || c == '–' || c == '-';
    }
    let palavras: Vec<&str> = out.split(' ').collect();
    let n = palavras.len();
    let junto = palavras
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let meio = i > 0 && i + 1 < n;
            match *p {
                "Da" | "De" | "Do" | "Das" | "Dos" | "E" | "Em" | "Ao" | "À" | "Às" if meio => p.to_lowercase(),
                _ => p.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let junto = re!(r"\bIot\b").replace_all(&junto, "IoT");
    re!(r"\b(?:Ii|Iii|Iv)\b").replace_all(&junto, |c: &regex::Captures| c[0].to_uppercase()).into_owned()
}

/// "3N1234 7N12" -> um horário por código, na ordem em que aparecem.
pub fn ler_horarios(txt: &str) -> Vec<Horario> {
    re!(r"\b([2-7]+)([MTN])(\d+)\b")
        .captures_iter(txt)
        .map(|c| Horario {
            dias: c[1].bytes().map(|b| b - b'1').collect(),
            turno: match &c[2] {
                "M" => Turno::Manha,
                "T" => Turno::Tarde,
                _ => Turno::Noite,
            },
            aulas: c[3].bytes().map(|b| b - b'0').collect(),
        })
        .collect()
}

/// "Ter e Sáb noite"; turnos diferentes ficam separados: "Seg manhã · Qua tarde".
pub fn dias_por_extenso(horarios: &[Horario]) -> String {
    let mut por_turno: Vec<(Turno, Vec<u8>)> = vec![];
    for h in horarios {
        let i = match por_turno.iter().position(|(t, _)| *t == h.turno) {
            Some(i) => i,
            None => {
                por_turno.push((h.turno, vec![]));
                por_turno.len() - 1
            }
        };
        for d in &h.dias {
            if !por_turno[i].1.contains(d) {
                por_turno[i].1.push(*d);
            }
        }
    }
    por_turno
        .iter()
        .map(|(t, ds)| {
            let nomes: Vec<&str> = ds.iter().map(|d| DIAS[*d as usize - 1]).collect();
            format!("{} {}", nomes.join(" e "), t.nome())
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

struct TextoHorario {
    codigo: String,
    horarios: Vec<Horario>,
    dias: String,
    periodo: String,
}
/// "3N1234 7N12 (03/08/2026 - 18/12/2026)".
fn ler_texto_horario(txt: &str) -> TextoHorario {
    let codigos: Vec<&str> = re!(r"\b[2-7]+[MTN]\d+\b").find_iter(txt).map(|m| m.as_str()).collect();
    let horarios = ler_horarios(txt);
    let periodo = re!(r"\((\d{2}/\d{2})/\d{4}\s*-\s*(\d{2}/\d{2})/\d{4}\)")
        .captures(txt)
        .map(|c| format!("{} – {}", &c[1], &c[2]))
        .unwrap_or_default();
    TextoHorario { codigo: codigos.join(" · "), dias: dias_por_extenso(&horarios), horarios, periodo }
}

pub struct LinhaTurma<'a> {
    pub id: String,
    pub nome: String,
    pub onclick: Option<&'a str>,
    local: String,
    horario: String,
}

/// Linhas de turma do portal: `td.descricao` (nome no link) e um código de horário em outra célula. Turma sem horário
/// (TCC, EAD) também conta, se tiver o link de abrir e as duas células `td.info`.
/// Os ids saem daqui tanto para montar as turmas quanto para achar o link certo ao abrir uma delas.
pub fn turmas_do_portal(doc: &Html) -> Vec<LinhaTurma<'_>> {
    let mut usados = HashSet::new();
    let mut out = vec![];
    for tr in doc.select(sel!("tr")) {
        let tds = filhos(tr, &["td"]);
        let Some(desc) = tds.iter().find(|td| td.value().classes().any(|c| c == "descricao")) else { continue };
        let Some(link) = desc.select(sel!("a")).next() else { continue };
        let nome = texto(link);
        let onclick = link.value().attr("onclick");
        let mut i = tds.iter().position(|td| td.id() != desc.id() && re!(r"\b[2-7]+[MTN]\d+\b").is_match(&texto(*td)));
        if i.is_none() && onclick.is_some_and(|o| o.contains("jsfcljs")) {
            i = tds
                .iter()
                .enumerate()
                .filter(|(_, td)| td.value().classes().any(|c| c == "info"))
                .nth(1)
                .map(|(i, _)| i);
        }
        let Some(i) = i.filter(|i| *i >= 1 && !nome.is_empty()) else { continue };
        out.push(LinhaTurma {
            id: id_unico(&slug(&nome), &mut usados),
            nome,
            onclick,
            local: texto(tds[i - 1]),
            horario: texto(tds[i]),
        });
    }
    out
}

fn nota(td: ElementRef) -> String {
    let v = texto(td);
    if v == "--" { String::new() } else { v }
}

fn ultimo_semestre(txt: &str) -> Option<String> {
    re!(r"\b\d{4}\.\d\b").find_iter(txt).last().map(|m| m.as_str().to_string())
}

/// "Relatório de Notas": uma `table.tabelaRelatorio` por semestre. O semestre de cada uma é o da legenda ou, sem
/// legenda, o último "AAAA.N" escrito antes dela (outros semestres soltos na página não deslocam os rótulos).
pub fn ler_notas(html: &str) -> Resultado<Vec<Periodo>> {
    let doc = carregar(html)?;
    let inicios: Vec<usize> = re!(r"(?i)<table\b[^>]*\btabelaRelatorio\b").find_iter(html).map(|m| m.start()).collect();
    let antes_da = |i: usize| {
        let fim = *inicios.get(i)?;
        let ini = if i > 0 { inicios[i - 1] } else { 0 };
        ultimo_semestre(&re!(r"<[^>]*>").replace_all(&html[ini..fim], " "))
    };
    let mut periodos = vec![];
    for (i, t) in doc.select(sel!("table.tabelaRelatorio")).enumerate() {
        let mut disciplinas = vec![];
        for tr in t.select(sel!("tr")) {
            let c = filhos(tr, &["td"]);
            if c.len() < 8 {
                continue;
            }
            disciplinas.push(Disciplina {
                codigo: texto(c[0]),
                nome: titulo(&texto(c[1])),
                notas: Notas {
                    u1: nota(c[2]),
                    u2: nota(c[3]),
                    rec: nota(c[4]),
                    resultado: nota(c[5]),
                    faltas: nota(c[6]),
                    situacao: nota(c[7]),
                },
            });
        }
        let legenda = t.select(sel!("caption")).next().map(texto).filter(|x| !x.is_empty());
        let legenda = legenda.or_else(|| t.select(sel!("tr")).next().map(texto)).and_then(|x| ultimo_semestre(&x));
        let semestre = legenda.or_else(|| antes_da(i)).unwrap_or_else(|| format!("[período {}]", i + 1));
        periodos.push(Periodo { semestre, disciplinas });
    }
    Ok(periodos)
}

fn ler_aluno(doc: &Html) -> Aluno {
    let t = texto_da_pagina(doc);
    let pendente: u32 = [
        re!(r"(?i)CH\. Obrigatória Pendente\s+(\d+)"),
        re!(r"(?i)CH\. Optativa Pendente\s+(\d+)"),
        re!(r"(?i)CH\. Complementar Pendente\s+(\d+)"),
    ]
    .iter()
    .map(|r| pega(&t, r).parse::<u32>().unwrap_or(0))
    .sum();
    let tem_ch = re!(r"(?i)CH\. \S+ Pendente").is_match(&t);
    Aluno {
        nome: titulo(&pega(&t, re!(r"(?i)Meus Dados Pessoais\s+(.+?)\s+Organização Didática"))),
        matricula: pega(&t, re!(r"(?i)Matrícula:\s*(\d+)")),
        curso: titulo(&pega(&t, re!(r"(?i)Curso:\s*(.+?)\s*(?:/|Nível:)"))),
        campus: titulo(&pega(&t, re!(r"(?i)(CAMPUS [A-ZÀ-Ú ]+?)\s*\("))),
        nivel: titulo(&pega(&t, re!(r"(?i)Nível:\s*(\S+)"))),
        status: titulo(&pega(&t, re!(r"(?i)Status:\s*(\S+)"))),
        entrada: pega(&t, re!(r"(?i)Entrada:\s*([\d.]+)")),
        mc: pega(&t, re!(r"\bMC:\s*([\d.,]+)")).replacen('.', ",", 1),
        ira: pega(&t, re!(r"\bIRA:\s*([\d.,]+)")).replacen('.', ",", 1),
        semestre: pega(&t, re!(r"(?i)Semestre atual:\s*([\d.]+)")),
        integralizado: pega(&t, re!(r"(?i)(\d+)%\s*Integralizado")),
        ch_pendente: if tem_ch { pendente.to_string() } else { String::new() },
        foto: ler_foto(doc.select(sel!(r#"img[src*="verFoto"]"#)).next().and_then(|i| i.value().attr("src"))),
    }
}

/// "Minhas atividades" (`#avaliacao-portal`): linhas de 3 células [ícone, data, atividade].
fn ler_tarefas(doc: &Html, id_da_turma: &HashMap<String, usize>, turmas: &[Turma]) -> Vec<Tarefa> {
    let mut linhas: Vec<ElementRef> = doc.select(sel!("#avaliacao-portal tr")).collect();
    if linhas.is_empty() {
        linhas = doc.select(sel!("tr")).collect();
    }
    let mut out: Vec<Tarefa> = vec![];
    for tr in linhas {
        let tds = filhos(tr, &["td"]);
        if tds.len() < 2 {
            continue;
        }
        let data = texto(tds[tds.len() - 2]);
        let Some(m) = re!(r"^(\d{2}/\d{2}/\d{4})(?:\s+(\d{2}:\d{2}))?(?:\s*\(.*\))?$").captures(&data) else {
            continue;
        };
        let bloco = tds[tds.len() - 1];
        let todo = texto(bloco);
        let rotulo = bloco.select(sel!("strong")).next().map(texto).unwrap_or_default(); // "Tarefa:" / "Avaliação:"
        let (turma, tipo, nome) = match todo.find(&rotulo).filter(|_| !rotulo.is_empty()) {
            Some(i) => (limpa(&todo[..i]), rotulo.trim_end_matches(':').to_string(), limpa(&todo[i + rotulo.len()..])),
            None => match re!(r"^(.+?)\s+([A-Za-zÀ-ú]+):\s*(.+)$").captures(&todo) {
                Some(c) => (c[1].to_string(), c[2].to_string(), c[3].to_string()),
                None => continue,
            },
        };
        if turma.is_empty() || nome.is_empty() {
            continue;
        }
        let prazo = match m.get(2) {
            Some(h) => format!("{} {}", &m[1], h.as_str()),
            None => m[1].to_string(),
        };
        out.push(Tarefa {
            // estável entre leituras (a posição na lista muda): é por ele que o app lembra o que já foi entregue
            id: slug(&format!("{turma} {tipo} {nome} {prazo}")),
            turma_id: id_da_turma.get(&chave(&turma)).map(|i| turmas[*i].id.clone()).unwrap_or_default(),
            turma: titulo(&turma),
            tipo,
            nome,
            prazo,
        });
    }
    out
}

pub fn ler_portal(html: &str, historico: &[Periodo]) -> Resultado<Dados> {
    let doc = carregar(html)?;
    let aluno = ler_aluno(&doc);

    let mut turmas: Vec<Turma> = vec![];
    let mut chaves: HashMap<String, usize> = HashMap::new();
    for l in turmas_do_portal(&doc) {
        let h = ler_texto_horario(&l.horario);
        chaves.entry(chave(&l.nome)).or_insert(turmas.len());
        turmas.push(Turma {
            id: l.id,
            nome: titulo(&l.nome),
            codigo: h.codigo,
            horarios: h.horarios,
            dias: h.dias,
            local: l.local,
            periodo: h.periodo,
            cor: turmas.len() % CORES,
            ..Default::default()
        });
    }

    // avisos: div.rotator, uma tabela por aviso (linha 1: "data - TURMA (semestre)"; linha 2: texto)
    for tb in doc.select(sel!("div.rotator table")) {
        let linhas: Vec<String> = tb.select(sel!("tr")).map(texto).collect();
        let [cab, msg, ..] = linhas.as_slice() else { continue };
        let Some(c) = re!(r"^(\d{2}/\d{2})/\d{4}\s*-\s*(.+?)\s*\(\d{4}\.\d\)$").captures(cab) else { continue };
        if let Some(i) = chaves.get(&chave(&c[2])).copied()
            && !msg.is_empty()
            && turmas[i].aviso.is_none()
        {
            turmas[i].aviso = Some(Aviso { data: c[1].to_string(), texto: msg.clone() });
        }
    }

    // notas do semestre atual, coladas nas turmas. No começo do semestre o relatório pode ainda não ter a tabela
    // dele: a primeira seria a do semestre passado e não pode ser usada.
    let do_atual = historico.iter().find(|p| p.semestre == aluno.semestre).or_else(|| {
        let primeira = historico.first()?;
        let conhecido = !aluno.semestre.is_empty() && ultimo_semestre(&primeira.semestre).is_some();
        (!conhecido).then_some(primeira)
    });
    for d in do_atual.map(|p| p.disciplinas.as_slice()).unwrap_or_default() {
        if let Some(i) = chaves.get(&chave(&d.nome)) {
            turmas[*i].notas = Some(d.notas.clone());
        }
    }

    let tarefas = ler_tarefas(&doc, &chaves, &turmas);
    Ok(Dados { aluno, turmas, tarefas, historico: historico.to_vec(), encerradas: vec![], ultimo: None })
}

/// Uma turma de "Ver turmas anteriores"; `onclick` é o link do SIGAA que abre a turma virtual.
#[derive(Debug, Clone, PartialEq)]
pub struct TurmaListada {
    pub semestre: String,
    pub componente: String,
    pub turma: Turma,
    pub onclick: Option<String>,
}

/// `table.listagem`: uma linha `td.periodo` por semestre e, abaixo, uma linha por turma:
/// [CÓDIGO - NOME, turma, CH, horário (datas), link "Acessar Turma Virtual"].
pub fn ler_turmas_anteriores(html: &str, historico: &[Periodo]) -> Resultado<Vec<TurmaListada>> {
    let doc = carregar(html)?;
    let mut out = vec![];
    let mut usados = HashSet::new();
    let (mut semestre, mut n) = (String::new(), 0);
    for tr in doc.select(sel!("table.listagem tr")) {
        let tds = filhos(tr, &["td"]);
        if let Some(p) = tds.iter().find(|td| td.value().classes().any(|c| c == "periodo")) {
            semestre = pega(&texto(*p), re!(r"(\d{4}\.\d)"));
            n = 0;
            continue;
        }
        if semestre.is_empty() || tds.len() < 4 {
            continue;
        }
        let disc = texto(tds[0]);
        let (componente, nome) = match re!(r"(?i)^([A-Z0-9.]+)\s*-\s*(.+)$").captures(&disc) {
            Some(c) => (c[1].to_string(), c[2].to_string()),
            None => (String::new(), disc.clone()),
        };
        if nome.is_empty() {
            continue;
        }
        let h = ler_texto_horario(&texto(tds[3]));
        // id estável e legível: "banco-de-dados-2026-1"
        let id = id_unico(&format!("{}-{}", slug(&nome), semestre.replace('.', "-")), &mut usados);
        let link = tr
            .select(sel!(r#"a[title="Acessar Turma Virtual"]"#))
            .next()
            .or_else(|| tr.select(sel!(r#"a[onclick*="frontEndIdTurma"]"#)).next());
        out.push(TurmaListada {
            semestre: semestre.clone(),
            componente,
            turma: Turma {
                id,
                nome: titulo(&nome),
                codigo: h.codigo,
                horarios: h.horarios,
                dias: h.dias,
                periodo: h.periodo,
                cor: n % CORES,
                ..Default::default()
            },
            onclick: link.and_then(|a| a.value().attr("onclick")).map(str::to_string),
        });
        n += 1;
    }
    Ok(com_notas(out, historico))
}

/// Cola nas turmas as notas do histórico: pelo código do componente e, só quando falta código, pelo nome.
pub fn com_notas(mut lista: Vec<TurmaListada>, historico: &[Periodo]) -> Vec<TurmaListada> {
    for x in &mut lista {
        let achada = historico.iter().find(|p| p.semestre == x.semestre).and_then(|p| {
            p.disciplinas.iter().find(|d| {
                if !x.componente.is_empty() && !d.codigo.is_empty() {
                    d.codigo.eq_ignore_ascii_case(&x.componente)
                } else {
                    chave(&d.nome) == chave(&x.turma.nome)
                }
            })
        });
        if let Some(d) = achada {
            x.turma.notas = Some(d.notas.clone());
        }
    }
    lista
}

/// Turmas do semestre atual que já encerraram: o SIGAA tira a turma do portal assim que ela acaba, e ela só continua
/// em "Ver turmas anteriores". Lá também aparecem as em andamento, que ficam de fora (comparadas pelo nome).
pub fn turmas_encerradas(portal: &[Turma], lista: &[TurmaListada], semestre: &str) -> Vec<TurmaListada> {
    if semestre.is_empty() {
        return vec![];
    }
    let ativas: HashSet<String> = portal.iter().map(|t| chave(&t.nome)).collect();
    lista
        .iter()
        .filter(|x| x.semestre == semestre && !ativas.contains(&chave(&x.turma.nome)))
        .cloned()
        .map(|mut x| {
            x.turma.encerrada = true;
            x
        })
        .collect()
}

/// Agrupa por semestre, do mais recente para o mais antigo. No atual entram as turmas do portal e as encerradas.
pub fn agrupar_semestres(dados: &Dados, lista: &[TurmaListada]) -> Semestres {
    let atual = dados.aluno.semestre.clone();
    let mut semestres: Vec<SemestreTurmas> = vec![SemestreTurmas {
        semestre: atual.clone(),
        turmas: dados.turmas.iter().chain(&dados.encerradas).cloned().collect(),
    }];
    for x in lista.iter().filter(|x| x.semestre != atual) {
        let mut t = x.turma.clone();
        t.encerrada = true;
        match semestres.iter_mut().find(|s| s.semestre == x.semestre) {
            Some(s) => s.turmas.push(t),
            None => semestres.push(SemestreTurmas { semestre: x.semestre.clone(), turmas: vec![t] }),
        }
    }
    semestres.sort_by(|a, b| b.semestre.cmp(&a.semestre));
    Semestres { atual, semestres }
}
