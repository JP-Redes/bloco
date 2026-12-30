use sigaa::portal::*;
use sigaa::tipos::*;

const PORTAL: &str = include_str!("paginas/portal.html");
const NOTAS: &str = include_str!("paginas/notas.html");

fn dias(c: &str) -> String {
    dias_por_extenso(&ler_horarios(c))
}

#[test]
fn horario_do_sigaa() {
    assert_eq!(dias("3N1234 7N12"), "Ter e Sáb noite");
    assert_eq!(dias("4N1234"), "Qua noite");
    assert_eq!(dias("2M12 4T34"), "Seg manhã · Qua tarde", "cada dia com o seu turno");
    assert_eq!(dias("2M1234 2T12"), "Seg manhã · Seg tarde", "sem 'Seg e Seg'");
    assert_eq!(dias("24M12 2M34"), "Seg e Qua manhã", "dia repetido aparece uma vez");
    assert_eq!(ler_horarios("7N12"), vec![Horario { dias: vec![6], turno: Turno::Noite, aulas: vec![1, 2] }]);
}

#[test]
fn nomes() {
    assert_eq!(titulo("INTRODUÇÃO À PROGRAMAÇÃO"), "Introdução à Programação");
    assert_eq!(titulo("PRÁTICAS ÀS SEXTAS E SÁBADOS"), "Práticas às Sextas e Sábados");
    assert_eq!(titulo("DESENVOLVIMENTO WEB II"), "Desenvolvimento Web II");
}

#[test]
fn notas_por_semestre() {
    let h = ler_notas(NOTAS).unwrap();
    assert_eq!(h.iter().map(|p| p.semestre.as_str()).collect::<Vec<_>>(), ["2026.2", "2026.1"]);
    assert_eq!(h[0].disciplinas[0].notas.u1, "9,1");
    assert_eq!(h[0].disciplinas[0].notas.resultado, "");
    assert_eq!(h[1].disciplinas[0].notas.situacao, "APROVADO");
}

#[test]
fn outro_semestre_na_pagina_nao_desloca_os_rotulos() {
    let h = ler_notas(&NOTAS.replacen("<body>", "<body>Entrada: 2025.1 ", 1)).unwrap();
    assert_eq!(h.iter().map(|p| p.semestre.as_str()).collect::<Vec<_>>(), ["2026.2", "2026.1"]);
    let h = ler_notas("<body>2024.1 2024.2<table class=\"tabelaRelatorio\"><caption>2026.2</caption><tr><td>A</td></tr></table></body>").unwrap();
    assert_eq!(h[0].semestre, "2026.2", "a legenda da própria tabela tem prioridade");
}

#[test]
fn ids_unicos_e_curtos() {
    let html = format!(
        "<body><table>
  <tr><td class=\"descricao\"><a>REDES</a></td><td>Sala 1</td><td>3N12</td></tr>
  <tr><td class=\"descricao\"><a>SEM HORÁRIO</a></td><td>EAD</td><td>-</td></tr>
  <tr><td class=\"descricao\"><a>REDES</a></td><td>Sala 2</td><td>5N12</td></tr>
  <tr><td class=\"descricao\"><a>{}</a></td><td>Sala 3</td><td>2N12</td></tr></table></body>",
        "A".repeat(90)
    );
    let ids: Vec<String> = ler_portal(&html, &[]).unwrap().turmas.into_iter().map(|t| t.id).collect();
    assert_eq!(&ids[..2], ["redes", "redes-t2"]);
    assert!(ids.iter().all(|i| i.len() <= 80));
    let doc = sigaa::html::carregar(&html).unwrap();
    assert_eq!(turmas_do_portal(&doc).into_iter().map(|t| t.id).collect::<Vec<_>>(), ids, "abrir usa os mesmos ids");
}

#[test]
fn portal_completo() {
    let d = ler_portal(PORTAL, &ler_notas(NOTAS).unwrap()).unwrap();
    assert_eq!(d.aluno.nome, "Maria Souza Lima");
    assert_eq!(d.aluno.matricula, "2024000001");
    assert_eq!(d.aluno.curso, "Redes de Computadores");
    assert_eq!(d.aluno.mc, "7,5000");
    assert_eq!(d.aluno.integralizado, "51");
    assert_eq!(d.aluno.ch_pendente, "1080");
    assert_eq!(d.aluno.semestre, "2026.2");
    assert_eq!(d.turmas.len(), 3);
    assert_eq!(d.turmas[2].nome, "Fundamentos da Internet das Coisas - IoT");
    assert_eq!(d.turmas[0].aviso.as_ref().unwrap().texto, "Nova tarefa: Envio do trabalho Final");
    assert_eq!(d.turmas[1].aviso.as_ref().unwrap().texto, "Novo Tópico de Aula: Não Haverá Aula");
    assert_eq!(d.turmas[0].local, "Laboratório 35");
    assert_eq!(d.turmas[0].dias, "Ter e Sáb noite");
    assert_eq!(d.turmas[0].periodo, "03/08 – 18/12");
    assert_eq!(d.turmas[0].notas.as_ref().unwrap().u1, "9,1");
    let t: Vec<_> = d.tarefas.iter().map(|t| (t.tipo.as_str(), t.prazo.as_str())).collect();
    assert_eq!(t, [("Tarefa", "30/11/2026 23:59"), ("Avaliação", "01/12/2026"), ("Avaliação", "03/12/2026")]);
    assert_eq!(d.tarefas[0].turma_id, d.turmas[2].id);
}

#[test]
fn id_da_tarefa_nao_muda_com_a_posicao() {
    let d = ler_portal(PORTAL, &[]).unwrap();
    let i = PORTAL.find("<tr class=\"odd\"><td style").unwrap();
    let f = PORTAL.find("<tr class=\"even\"").unwrap();
    let sem_primeira = format!("{}{}", &PORTAL[..i], &PORTAL[f..]);
    let e = ler_portal(&sem_primeira, &[]).unwrap();
    assert_eq!(e.tarefas.len(), 2);
    assert_eq!(e.tarefas[0].id, d.tarefas[1].id);
}

#[test]
fn notas_do_semestre_passado_nao_sao_coladas() {
    let mut h = vec![Periodo {
        semestre: "2026.1".into(),
        disciplinas: vec![Disciplina {
            codigo: "RCC1721".into(),
            nome: "Cabeamento Estruturado".into(),
            notas: Notas { u1: "3,0".into(), situacao: "REPROVADO".into(), ..Default::default() },
        }],
    }];
    assert_eq!(ler_portal(PORTAL, &h).unwrap().turmas[0].notas, None);
    h[0].semestre = "[período 1]".into();
    assert_eq!(
        ler_portal(PORTAL, &h).unwrap().turmas[0].notas.as_ref().unwrap().u1,
        "3,0",
        "sem rótulo: vale a primeira"
    );
}

#[test]
fn turma_sem_horario_esta_em_andamento() {
    let html = r#"<body>Semestre atual: 2026.2<table><tr><td class="descricao"><a onclick="jsfcljs(document.getElementById('f'),{'a':'b'},'')">TCC</a></td><td class="info">EAD</td><td class="info"><center></center></td><td></td></tr></table></body>"#;
    let d = ler_portal(html, &[]).unwrap();
    let t = &d.turmas[0];
    assert_eq!((t.id.as_str(), t.dias.as_str(), t.codigo.as_str(), t.local.as_str()), ("tcc", "", "", "EAD"));
    let lista = ler_turmas_anteriores(r#"<table class="listagem"><tr><td class="periodo">2026.2</td></tr><tr><td>X1 - TCC</td><td>01</td><td>60h</td><td></td><td></td></tr></table>"#, &[]).unwrap();
    assert_eq!(lista.len(), 1);
    assert!(turmas_encerradas(&d.turmas, &lista, "2026.2").is_empty());
}

fn anteriores() -> String {
    let link = |id: &str| {
        format!(
            r##"<a href="#" title="Acessar Turma Virtual" onclick="if(typeof jsfcljs == 'function'){{jsfcljs(document.getElementById('j_id_jsp_1_2'),{{'j_id_jsp_1_2:j_id_jsp_1_4':'j_id_jsp_1_2:j_id_jsp_1_4','frontEndIdTurma':'{id}','inciadoPelaBusca':'true'}},'');}}return false"><img src="/sigaa/img/avancar.gif"></a>"##
        )
    };
    format!(
        r#"<body><form id="j_id_jsp_1_2" action="/sigaa/portais/discente/turmas.jsf"><input type="hidden" name="javax.faces.ViewState" value="j_id2"></form>
  <table class="listagem"><thead><tr><th>Disciplina</th><th>Turma</th><th>CH Total</th><th>Horário</th><th></th></tr></thead><tbody>
  <tr class="destaque no-hover"><td class="periodo" colspan="6">2026.2</td></tr>
  <tr class="linhaPar"><td>RCC0001 - CABEAMENTO ESTRUTURADO</td><td>01</td><td>90h</td><td>3N1234 7N12 (03/08/2026 - 18/12/2026)</td><td>{}</td></tr>
  <tr class="destaque no-hover"><td class="periodo" colspan="6">2026.1</td></tr>
  <tr class="linhaImpar"><td>RCC0002 - BANCO DE DADOS</td><td>01</td><td>60h</td><td>4N1234 7N4 (19/02/2026 - 29/05/2026)</td><td>{}</td></tr>
  <tr class="linhaPar"><td>RCC0003 - BANCO DE DADOS</td><td>02</td><td>60h</td><td>5N12 (19/02/2026 - 29/05/2026)</td><td>{}</td></tr>
  </tbody></table></body>"#,
        link("A1"),
        link("B2"),
        link("C3")
    )
}

#[test]
fn turmas_anteriores() {
    let h = [Periodo {
        semestre: "2026.1".into(),
        disciplinas: vec![Disciplina {
            codigo: "RCC0002".into(),
            nome: "Banco de Dados".into(),
            notas: Notas { resultado: "8,5".into(), ..Default::default() },
        }],
    }];
    let l = ler_turmas_anteriores(&anteriores(), &h).unwrap();
    let ids: Vec<_> = l.iter().map(|x| (x.semestre.as_str(), x.turma.id.as_str())).collect();
    assert_eq!(
        ids,
        [
            ("2026.2", "cabeamento-estruturado-2026-2"),
            ("2026.1", "banco-de-dados-2026-1"),
            ("2026.1", "banco-de-dados-2026-1-t2")
        ]
    );
    assert_eq!(l[0].turma.nome, "Cabeamento Estruturado");
    assert_eq!(l[0].turma.dias, "Ter e Sáb noite");
    assert_eq!(l[1].turma.periodo, "19/02 – 29/05");
    assert_eq!(l[1].componente, "RCC0002");
    assert_eq!(l[1].turma.notas.as_ref().unwrap().resultado, "8,5", "pelo código do componente");
    assert_eq!(l[2].turma.notas, None);
    assert!(l[1].onclick.as_ref().unwrap().contains("'frontEndIdTurma':'B2'"));
    assert_ne!(l[2].turma.cor, l[1].turma.cor);
}

#[test]
fn encerradas_e_semestres() {
    let l = ler_turmas_anteriores(&anteriores(), &[]).unwrap();
    let t = |n: &str| Turma { id: n.into(), nome: n.into(), ..Default::default() };
    assert!(
        turmas_encerradas(&[t("CABEAMENTO  ESTRUTURADO")], &l, "2026.2").is_empty(),
        "em andamento, mesmo com caixa diferente"
    );
    let e = turmas_encerradas(&[t("Outra")], &l, "2026.2");
    assert_eq!(e.len(), 1);
    assert!(e[0].turma.encerrada && !l[0].turma.encerrada);
    assert!(turmas_encerradas(&[t("Outra")], &l, "").is_empty(), "sem semestre atual: nada");

    let mut d = Dados { turmas: vec![t("Outra")], encerradas: vec![e[0].turma.clone()], ..Default::default() };
    d.aluno.semestre = "2026.2".into();
    let s = agrupar_semestres(&d, &l);
    let r: Vec<_> = s.semestres.iter().map(|x| (x.semestre.as_str(), x.turmas.len())).collect();
    assert_eq!(r, [("2026.2", 2), ("2026.1", 2)]);
    assert!(s.semestres[1].turmas.iter().all(|t| t.encerrada));
}
