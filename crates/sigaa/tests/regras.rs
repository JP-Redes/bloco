use sigaa::agenda::*;
use sigaa::avisos::ler_avisos;
use sigaa::calculo::*;
use sigaa::tipos::*;
use time::macros::{date, datetime};

fn turma(id: &str, horarios: &[(&[u8], Turno, &[u8])], periodo: &str) -> Turma {
    Turma {
        id: id.into(),
        nome: id.into(),
        periodo: periodo.into(),
        horarios: horarios.iter().map(|(d, t, a)| Horario { dias: d.to_vec(), turno: *t, aulas: a.to_vec() }).collect(),
        ..Default::default()
    }
}

#[test]
fn datas() {
    let q = date!(2026 - 11 - 18);
    assert_eq!((iso(q).as_str(), dia_mes(q).as_str(), dia_semana(q)), ("2026-11-18", "18/11", 3));
    assert_eq!(segunda_da_semana(q), date!(2026 - 11 - 16));
    assert_eq!(segunda_da_semana(date!(2026 - 11 - 22)), date!(2026 - 11 - 16), "domingo é o fim da semana");
    assert_eq!(de_iso("2026-11-18"), Some(q));
    for ruim in ["2026-02-30", "2026-1-1", "18/11/2026", "", "2026-11-18-1"] {
        assert_eq!(de_iso(ruim), None, "{ruim}");
    }
}

#[test]
fn data_no_fuso() {
    let meia_noite_utc = 1_796_083_200; // 01/12/2026 00:00 UTC
    assert_eq!(data_local(meia_noite_utc, 0), (date!(2026 - 12 - 01), 0));
    assert_eq!(data_local(meia_noite_utc, -3), (date!(2026 - 11 - 30), 21 * 60));
}

#[test]
fn periodo_da_turma() {
    let p = "03/08 – 18/12";
    assert!(no_periodo(p, date!(2026 - 08 - 03)) && no_periodo(p, date!(2026 - 12 - 18)));
    assert!(!no_periodo(p, date!(2026 - 12 - 19)) && !no_periodo(p, date!(2026 - 07 - 31)));
    let vira = "01/12 – 28/02";
    assert!(no_periodo(vira, date!(2027 - 01 - 15)) && !no_periodo(vira, date!(2026 - 07 - 15)));
    assert!(no_periodo("", date!(2026 - 07 - 15)), "sem período conhecido vale qualquer data");
}

#[test]
fn aulas_e_aula_de_agora() {
    use Turno::*;
    let ts = [
        turma("cab", &[(&[2], Noite, &[1, 2, 3, 4]), (&[6], Noite, &[1, 2])], "03/08 – 18/12"),
        turma("iot", &[(&[2], Manha, &[1])], "03/08 – 18/12"),
    ];
    let ter = date!(2026 - 11 - 17);
    let v: Vec<_> = aulas_do_dia(&ts, ter).iter().map(|(v, t)| (v.turno, v.aula, t.id.clone())).collect();
    assert_eq!(v.len(), 5);
    assert_eq!(v[0], (Manha, 1, "iot".into()), "manhã antes da noite");
    assert_eq!(aulas_do_dia(&ts, date!(2026 - 11 - 21)).len(), 2, "sábado só tem duas");
    assert!(aulas_do_dia(&ts, date!(2026 - 12 - 29)).is_empty(), "depois do fim do período");
    let mut fim = ts[0].clone();
    fim.encerrada = true;
    assert!(vagas_no_dia(&fim, ter).is_empty());

    let h = [HoraAula { turno: Noite, aula: 1, inicio: "19:00".into(), fim: "19:50".into() }];
    let a = aula_agora(&ts, &h, ter, 19 * 60 + 30).unwrap();
    assert_eq!((a.turma.id.as_str(), a.passados, a.duracao), ("cab", 30, 50));
    assert_eq!(aula_agora(&ts, &h, ter, 19 * 60 + 50), None, "acabou");
    assert_eq!(aula_agora(&ts, &[], ter, 19 * 60 + 30), None, "sem tabela de horas não inventa");
}

#[test]
fn prazos() {
    assert_eq!(ler_prazo("30/11/2026 23:59"), Some((date!(2026 - 11 - 30), Some(1439))));
    assert_eq!(prazo_curto("30/11/2026 23:59"), "30/11 23:59");
    assert_eq!(prazo_curto("01/12/2026"), "01/12");
    assert_eq!(prazo_curto("a combinar"), "a combinar");
    let d = date!(2026 - 11 - 30);
    assert!(!vencido("30/11/2026 23:59", d, 1380) && vencido("30/11/2026 19:00", d, 1380));
    assert!(!vencido("30/11/2026", d, 1439) && vencido("29/11/2026", d, 0) && !vencido("a combinar", d, 0));
    let t = |p: &str| Tarefa { prazo: p.into(), ..Default::default() };
    assert_eq!(prazos_do_dia(&[t("30/11/2026 23:59"), t("30/11/2025"), t("01/12/2026")], d).len(), 1);
}

#[test]
fn marcacoes() {
    let m = |id: &str, titulo: &str, data: &str, hora: Option<&str>| Marcacao {
        id: id.into(),
        titulo: titulo.into(),
        data: data.into(),
        hora: hora.map(Into::into),
        tipo: TipoMarcacao::Prova,
        turma_id: None,
        feito: false,
    };
    let mut l = sanear(vec![
        m("1", " Prova ", "2026-11-18", None),
        m("2", "Cedo", "2026-11-18", Some("08:00")),
        m("3", "", "2026-11-18", None),
        m("4", "x", "2026-02-30", None),
        m("5", &"y".repeat(300), "2026-11-17", Some("25:00")),
    ]);
    ordenar(&mut l);
    assert_eq!(l.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["5", "2", "1"]);
    assert_eq!((l[0].titulo.len(), l[0].hora.as_deref()), (120, None), "hora impossível sai");
    assert_eq!(l[2].titulo, "Prova");
    assert_eq!(sanear(vec![l[0].clone(); 600]).len(), MAX_MARCACOES);
}

fn detalhe(ch: &str, faltas: &[u32]) -> DetalheTurma {
    let dias =
        faltas.iter().map(|f| DiaFrequencia { data: "01/09".into(), situacao: String::new(), faltas: *f }).collect();
    DetalheTurma {
        frequencia: Some(Frequencia { aulas_ch: ch.into(), dias, ..Default::default() }),
        ..Default::default()
    }
}

#[test]
fn limite_de_faltas() {
    let t = Turma::default();
    let d = detalhe("72", &[4, 0, 4]);
    assert_eq!((limite_faltas(&d), faltas_restantes(&t, &d)), (Some(18), Some(10)));
    assert_eq!(faltas_restantes(&t, &detalhe("48", &[13])), Some(-1), "passou do limite");
    for sem in [DetalheTurma::default(), detalhe("", &[4]), detalhe("0", &[])] {
        assert_eq!((limite_faltas(&sem), faltas_restantes(&t, &sem)), (None, None), "sem carga horária não há conta");
    }
    let com = Turma { notas: Some(Notas { faltas: "8".into(), ..Default::default() }), ..Default::default() };
    assert_eq!((faltas(&com, None), faltas(&t, None)), (Some(8), None));
}

#[test]
fn notas() {
    assert_eq!((numero("9,1"), numero("--"), numero("")), (Some(9.1), None, None));
    assert_eq!((br(8.25, 1), br(8.3912, 2), br(10.0, 1)), ("8,3".into(), "8,39".into(), "10,0".into()));
    assert_eq!(nota_necessaria(&[9.1]), Necessaria::Nota(4.9));
    assert_eq!(nota_necessaria(&[6.0]), Necessaria::Nota(8.0));
    assert_eq!(nota_necessaria(&[2.0]), Necessaria::Impossivel);
    assert_eq!(nota_necessaria(&[10.0, 10.0, 10.0]), Necessaria::Garantida);
    assert!((media_com(&[9.1], 4.9) - 7.0).abs() < 1e-9);
    let Necessaria::Nota(n) = nota_necessaria(&[7.3, 6.45]) else { panic!() };
    assert!(media_com(&[7.3, 6.45], n) >= 7.0, "arredonda para cima, nunca para uma nota que não basta");
    let d = DetalheTurma {
        avaliacoes: Some(Avaliacoes { av1: "8,0".into(), av2: "9,0".into(), ..Default::default() }),
        ..Default::default()
    };
    let mut t = Turma::default();
    assert_eq!((media_da_turma(&t, Some(&d)), media_da_turma(&t, None)), (Some(8.5), None));
    t.notas = Some(Notas { resultado: "7,8".into(), ..Default::default() });
    assert_eq!(media_da_turma(&t, Some(&d)), Some(7.8), "o resultado final vale mais");
}

#[test]
fn avisos_de_manutencao() {
    let j = format!(
        r#"[{{"titulo":"Manutenção","texto":"Datacenter desligado.","previsao":"Após o Natal","inicio":"2026-12-24T14:30:00-03:00","bloquearLogin":true}},
        {{"titulo":"Antigo","texto":"Já passou.","fim":"2026-12-01T00:00:00-03:00"}},{{"titulo":"","texto":"sem título"}},
        {{"titulo":"{}","texto":"{}"}},"lixo"]"#,
        "x".repeat(200),
        "y".repeat(2000)
    );
    let a = ler_avisos(&j, datetime!(2026-12-23 12:00 -3), None, None);
    assert_eq!(a.len(), 2);
    assert_eq!((a[0].previsao.as_deref(), a[0].ativo, a[0].bloqueia_login), (Some("Após o Natal"), false, false));
    assert_eq!((a[1].titulo.len(), a[1].texto.len()), (80, 800));
    let a = ler_avisos(&j, datetime!(2026-12-25 10:00 -3), None, None);
    assert!(a[0].ativo && a[0].bloqueia_login);
    assert!(ler_avisos("{não é json", datetime!(2026-12-25 10:00 -3), None, None).is_empty());
}

#[test]
fn aviso_sai_quando_o_sigaa_volta() {
    let agora = datetime!(2026-12-26 10:00 -3);
    let (antes, depois) = (datetime!(2026-12-24 13:30 -3), datetime!(2026-12-24 15:30 -3));
    let j = r#"{"titulo":"M","texto":"x","inicio":"2026-12-24T14:30:00-03:00","bloquearLogin":true}"#;
    assert_eq!(ler_avisos(j, agora, Some(antes), None).len(), 1, "no ar só antes do início: continua");
    assert!(ler_avisos(j, agora, Some(depois), None).is_empty());
    let preso = j.replace('}', r#","liberarQuandoVoltar":false}"#);
    assert!(ler_avisos(&preso, agora, Some(depois), None)[0].bloqueia_login);
    let sem = r#"{"titulo":"M","texto":"x"}"#;
    assert_eq!(ler_avisos(sem, agora, Some(antes), Some(depois)).len(), 1);
    assert!(ler_avisos(sem, agora, Some(depois), Some(antes)).is_empty());
}

#[test]
fn mes_em_semanas() {
    let d = |a, m, x| sigaa::agenda::data(a, m, x).unwrap();
    use sigaa::agenda::{outro_mes, primeiro_do_mes, semanas_do_mes};
    assert_eq!(primeiro_do_mes(d(2026, 12, 30)), d(2026, 12, 1));
    assert_eq!((outro_mes(d(2026, 12, 31), 1), outro_mes(d(2027, 1, 31), -1)), (d(2027, 1, 1), d(2026, 12, 1)));
    let v = semanas_do_mes(d(2026, 12, 30));
    assert_eq!((v[0], *v.last().unwrap(), v.len()), (d(2026, 11, 30), d(2027, 1, 3), 35));
    // fevereiro de 2027 começa numa segunda e cabe em 4 semanas; agosto de 2026 precisa de 6
    assert_eq!((semanas_do_mes(d(2027, 2, 9)).len(), semanas_do_mes(d(2026, 8, 1)).len()), (28, 42));
}
