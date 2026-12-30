//! Modo demonstração: dados fictícios de dentro do app. Nunca acessa o SIGAA.
use serde::Deserialize;
use sigaa::agenda::{HoraAula, Marcacao, TipoMarcacao, data};
use sigaa::contrato::{Guardado, Pessoal};
use sigaa::tipos::*;
use std::sync::OnceLock;
use time::Date;

#[derive(Deserialize)]
pub struct Demo {
    pub dados: Dados,
    pub detalhes: Vec<DetalheTurma>,
    pub semestres: Semestres,
    pub extras: TurmaExtras,
    pub pessoais: DadosPessoais,
}
pub fn demo() -> &'static Demo {
    static D: OnceLock<Demo> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../demo.json")).expect("demo.json"))
}
/// A demonstração se passa sempre numa quarta de aula, às 19h30.
pub fn agora() -> (Date, u16) {
    (data(2026, 11, 18).expect("data"), 19 * 60 + 30)
}
/// Só esta turma tem plano, programa e participantes de exemplo.
pub const TURMA_COM_EXTRAS: &str = "cab";

pub fn guardado(fim: bool) -> Guardado {
    let d = demo();
    let mut dados = d.dados.clone();
    if fim {
        let mut t = std::mem::take(&mut dados.turmas);
        for x in &mut t {
            x.encerrada = true;
            x.notas = Some(Notas {
                u1: "8,0".into(),
                u2: "8,6".into(),
                resultado: "8,3".into(),
                faltas: "4".into(),
                situacao: "APROVADO".into(),
                ..Default::default()
            });
        }
        dados.tarefas.clear();
        dados.encerradas.extend(t);
    }
    let h = |a: u8, i: &str, f: &str| HoraAula { turno: Turno::Noite, aula: a, inicio: i.into(), fim: f.into() };
    let horas = vec![h(1, "19:00", "19:50"), h(2, "19:50", "20:40"), h(3, "20:50", "21:40"), h(4, "21:40", "22:30")];
    Guardado { horas_de: dados.aluno.semestre.clone(), dados, detalhes: d.detalhes.clone(), atualizado_em: 0, horas }
}
pub fn pessoal() -> Pessoal {
    Pessoal {
        marcacoes: vec![Marcacao {
            id: "a1".into(),
            titulo: "Estudar para a Avaliação 03".into(),
            data: "2026-11-18".into(),
            hora: Some("18:00".into()),
            tipo: TipoMarcacao::Prova,
            turma_id: Some("red".into()),
            feito: false,
        }],
        ..Default::default()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn dados_da_demonstracao_sao_validos() {
        let g = guardado(false);
        assert_eq!((g.dados.turmas.len(), g.dados.encerradas.len(), g.dados.tarefas.len()), (5, 1, 5));
        assert!(g.dados.turmas.iter().all(|t| !t.horarios.is_empty()));
        let (d, m) = agora();
        let a = sigaa::agenda::aula_agora(&g.dados.turmas, &g.horas, d, m).expect("aula em andamento");
        assert_eq!((a.turma.id.as_str(), a.passados, a.duracao), ("red", 30, 50));
        let cab = g.detalhes.iter().find(|d| d.turma_id == "cab").unwrap();
        assert_eq!(sigaa::calculo::limite_faltas(cab), Some(18));
        assert!(g.dados.tarefas.iter().all(|t| sigaa::agenda::ler_prazo(&t.prazo).is_some()));
        assert!(demo().extras.participantes.is_some() && demo().extras.programa.is_some());
        assert!(guardado(true).dados.turmas.is_empty());
    }
}
