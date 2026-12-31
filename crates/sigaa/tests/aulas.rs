use sigaa::aulas::*;
use sigaa::tipos::*;
use std::time::{Duration, Instant};

#[test]
fn frequencia_e_andamento() {
    let html = "<body>Aulas (Ministradas/Total): 76 / 72 <div>106%</div>
  <table><tr><td>Data</td><td>Situação</td></tr>
  <tr><td>21/10/2026</td><td>Presente</td></tr><tr><td>28/10/2026</td><td>4 Falta(s)</td></tr></table>
  Presenças Registradas: 72 Número de Aulas com Registro de Frequência: 76
  Porcentagem de Frequência em relação as Aulas com Registro de Frequência: 100%
  Número de Aulas definidas pela CH do Componente: 72 Porcentagem de Frequência em relação a CH: 100%</body>";
    let f = ler_frequencia(html).unwrap().unwrap();
    assert_eq!(
        (f.presencas.as_str(), f.aulas_registradas.as_str(), f.pct_ch.as_str(), f.aulas_ch.as_str()),
        ("72", "76", "100", "72")
    );
    assert_eq!(f.dias.iter().map(|d| (d.data.as_str(), d.faltas)).collect::<Vec<_>>(), [("21/10", 0), ("28/10", 4)]);
    assert_eq!(
        ler_andamento(html).unwrap(),
        Some(Andamento { ministradas: "76".into(), total: "72".into(), pct: "106".into() })
    );
    assert_eq!(ler_frequencia("<body>Nada lançado</body>").unwrap(), None, "sem dado não vira zero");
}

#[test]
fn notas_por_avaliacao() {
    let html = "<table><tr><th>Matrícula</th></tr><tr><td>2024000001</td><td>ALUNO</td><td>10,0</td><td>9,0</td><td></td><td></td><td></td><td></td><td>4</td><td>--</td></tr></table>";
    let a = ler_avaliacoes(html).unwrap().unwrap();
    assert_eq!(a, Avaliacoes { av1: "10,0".into(), av2: "9,0".into(), ..Default::default() });
    assert_eq!(ler_avaliacoes("<body></body>").unwrap(), None);
}

#[test]
fn topicos_e_novidades() {
    let html = r##"<body><div id="menu"><a><div class="itemMenu">Frequência</div></a></div>
  <div>Atividades 28/10 Novo conteúdo adicionado 14/10 Novo Tópico de Aula: Viagem Técnica 05/08 Novo Tópico de Aula: 1. Introdução Avaliações 09/09 19:00 1ª Avaliação</div>
  <div id="conteudo">
   <div class="topico"><h3>1. Introdução (05/08/2026 - 05/08/2026)</h3><div><a href="#">Aula_01_Introducao.pdf</a></div></div>
   <div class="topico"><h3>3. DHCP (19/08/2026 - 19/08/2026)</h3>
     <div><a href="#">Aula_3_DHCP_2026.pdf</a></div>
     <div><a href="https://exemplo.org/video">Video de Apoio (Link Externo)</a></div></div>
   <div class="topico"><h3>6. Avaliação 1 - AV1 (09/09/2026 - 09/09/2026)</h3></div>
  </div></body>"##;
    let t = ler_conteudo(html).unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!((t[0].titulo.as_str(), t[0].inicio.as_str()), ("Introdução", "05/08"));
    let itens: Vec<_> = t[1].itens.iter().map(|i| (i.titulo.as_str(), i.tipo)).collect();
    assert_eq!(itens, [("Aula_3_DHCP_2026.pdf", TipoItem::Arquivo), ("Video de Apoio", TipoItem::Video)]);
    assert_eq!(t[1].itens[1].url.as_deref(), Some("https://exemplo.org/video"));
    assert!(t[2].itens.is_empty());
    let n = ler_novidades(html).unwrap();
    assert_eq!(n.iter().map(|x| x.data.as_str()).collect::<Vec<_>>(), ["28/10", "14/10", "05/08"]);
    assert_eq!(n[0].texto, "Novo conteúdo adicionado");
}

#[test]
fn texto_do_professor() {
    let divs = r##"<body><div id="menu"><a><div class="itemMenu">Frequência</div></a></div>
  <div id="conteudo">
   <div class="topico"><div class="titulo">16 - Revisão (26/11/2026 - 26/11/2026)</div>
     <div class="conteudo"><p>Exercícios de revisão.</p><a href="#">Lista_revisao.pdf</a></div></div>
   <div class="topico"><div class="titulo">17 - Avaliação 03 (03/12/2026 - 03/12/2026)</div>
     <div class="conteudo"><p><b>Avaliação teórica e sem consulta.</b></p><h4>Conteúdo</h4><p>- Todo o conteúdo visto até agora.</p></div></div>
  </div><div id="rodape">SIGAA | 3.5.12 Copyright</div></body>"##;
    let esperado = "Avaliação teórica e sem consulta.\nConteúdo\n- Todo o conteúdo visto até agora.";
    let t = ler_conteudo(divs).unwrap();
    assert_eq!(t.iter().map(|x| x.titulo.as_str()).collect::<Vec<_>>(), ["Revisão", "Avaliação 03"]);
    assert_eq!(t[0].descricao.as_deref(), Some("Exercícios de revisão."));
    assert_eq!(t[0].itens[0].titulo, "Lista_revisao.pdf");
    assert_eq!(t[1].descricao.as_deref(), Some(esperado));

    let tabela = r#"<body><table id="conteudo"><tr><td><h3>17 - Avaliação 03 (03/12/2026 - 03/12/2026)</h3>
   Avaliação teórica e sem consulta.<br><br>Conteúdo<br>- Todo o conteúdo visto até agora.</td></tr></table>Rodapé</body>"#;
    assert_eq!(ler_conteudo(tabela).unwrap()[0].descricao.as_deref(), Some(esperado));

    let so_material = ler_conteudo(
        r##"<body><div><h3>1. Intro (05/08/2026 - 05/08/2026)</h3><a href="#">Aula1.pdf</a></div></body>"##,
    )
    .unwrap();
    assert_eq!(so_material[0].descricao, None);
    let longo = ler_conteudo(&format!(
        "<body><div><h3>1. Intro (05/08/2026 - 05/08/2026)</h3><p>{}</p></div></body>",
        "x".repeat(5000)
    ))
    .unwrap();
    assert!(longo[0].descricao.as_ref().unwrap().chars().count() <= 2000);
}

#[test]
fn html_escrito_pelo_professor_e_so_texto() {
    let t = ler_conteudo("<body><div><h3>1. &lt;img src=x&gt; (05/08/2026 - 05/08/2026)</h3><p>&lt;script&gt;x()&lt;/script&gt;</p></div></body>").unwrap();
    assert_eq!(t[0].titulo, "<img src=x>");
    assert_eq!(t[0].descricao.as_deref(), Some("<script>x()</script>"), "a interface mostra como texto");
}

#[test]
fn tarefa_com_prazo_e_aula_cancelada() {
    let oc = "jsfcljs(document.getElementById('formAva'),{'formAva:x:31:listaMateriais:0:idEnviarMaterialTarefa':'formAva:x:31:listaMateriais:0:idEnviarMaterialTarefa','id':'36286093'},'');";
    let html = format!(
        r##"<body><div id="conteudo">
  <div class="topico-aula"><div class="titulo">Apresentação do Trabalho Final (01/12/2026 - 01/12/2026) <small><i></i></small></div>
   <div class="conteudotopico"><p><span>Apresentação do Trabalho Final e encerramento da disciplina.</span></p>
    <div class="item"><img src="/sigaa/img/porta_arquivos/icones/tarefa.png">&nbsp;<a id="formAva:x:31:listaMateriais:0:idEnviarMaterialTarefa" href="#" onclick="{oc}"> Envio do trabalho Final</a>
     <div class="descricao-item"><span>Inicia em 30/11/2026 &agrave;s 0h 0 e finaliza em 30/11/2026 &agrave;s 23h 59</span></div></div></div></div>
  <div class="topico-aula"><div class="titulo"><span style="color:red">N&atilde;o Haver&aacute; Aula</span><span style="color:red"> (15/12/2026) </span></div>
   <div class="conteudotopico"><p>Data prevista para aplica&ccedil;&atilde;o do exame final, portanto n&atilde;o haver&aacute; aula.</p></div></div>
  </div></body>"##
    );
    let t = ler_conteudo(&html).unwrap();
    let r: Vec<_> = t.iter().map(|x| (x.titulo.as_str(), x.inicio.as_str(), x.fim.as_str())).collect();
    assert_eq!(r, [("Apresentação do Trabalho Final", "01/12", "01/12"), ("Não Haverá Aula", "15/12", "15/12")]);
    assert_eq!(t[0].descricao.as_deref(), Some("Apresentação do Trabalho Final e encerramento da disciplina."));
    assert_eq!(
        t[0].itens,
        [ItemTopico {
            titulo: "Envio do trabalho Final".into(),
            tipo: TipoItem::Tarefa,
            descricao: Some("30/11/2026 às 00:00 até 30/11/2026 às 23:59".into()),
            url: None,
            arquivo: None,
        }]
    );
    assert_eq!(
        t[1].descricao.as_deref(),
        Some("Data prevista para aplicação do exame final, portanto não haverá aula.")
    );
}

#[test]
fn id_do_arquivo() {
    let oc = "if(typeof jsfcljs == 'function'){jsfcljs(document.getElementById('formAva'),{'formAva:j_id_jsp_1_323:0:listaMateriais:0:j_id_jsp_1_386':'formAva:j_id_jsp_1_323:0:listaMateriais:0:j_id_jsp_1_386','id':'C237324C4A249C5B8CA1'},'_blank');}return false";
    assert_eq!(id_arquivo(oc).as_deref(), Some("C237324C4A249C5B8CA1"));
    assert_eq!(id_arquivo("jsfcljs(document.getElementById('menu'),{'a':'b'},'')"), None);
    let html = format!(
        r##"<body><div><h3>1. Introdução (05/08/2026 - 05/08/2026)</h3><span><a href="#" onclick="{oc}">Slides da aula 1</a></span><span><a href="#" onclick="{oc}">Vídeo da aula gravada</a></span></div></body>"##
    );
    for i in &ler_conteudo(&html).unwrap()[0].itens {
        assert_eq!(
            (i.tipo, i.arquivo.as_deref()),
            (TipoItem::Arquivo, Some("C237324C4A249C5B8CA1")),
            "sem extensão continua baixável"
        );
    }
}

#[test]
fn professores() {
    let html = r##"<body><fieldset><legend> Docentes (1)</legend></fieldset><table class="participantes"><tbody><tr><td><img></td><td><strong><a href="#/x">PROFESSOR EXEMPLO DA SILVA</a></strong><br>Departamento: <em>CAMPUS SOMBRIO</em></td></tr></tbody></table><br>
  <fieldset><legend>Discentes (7)</legend></fieldset><table class="participantes"><tr><td><strong><a>ALUNO UM</a></strong></td></tr></table></body>"##;
    assert_eq!(ler_professores(html).unwrap(), ["PROFESSOR EXEMPLO DA SILVA"]);
    let sem = r#"<fieldset><legend>Docentes (0)</legend></fieldset><fieldset><legend>Discentes (1)</legend></fieldset><table><tr><td><strong>ALUNO UM</strong></td></tr></table>"#;
    assert!(ler_professores(sem).unwrap().is_empty(), "aluno nunca vira professor");
}

#[test]
fn pagina_enorme_em_tempo_linear_e_com_limite() {
    let html = format!(
        "<html><body><div>{}</div></body></html>",
        r##"<p>t (01/01/2026)</p><a href="#">x.pdf</a>"##.repeat(16_000)
    );
    let t = Instant::now();
    let r = ler_conteudo(&html).unwrap();
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    assert_eq!(r.len(), 500);
    assert!(r.iter().all(|t| t.itens.len() == 1));
}

#[test]
fn aninhamento_absurdo_e_recusado_na_hora() {
    let fundo = |n: usize| {
        format!(
            r##"<html><body>{}<h3>1. A (01/01/2026)</h3><a href="#">a.pdf</a>{}</body></html>"##,
            "<div>".repeat(n),
            "</div>".repeat(n)
        )
    };
    assert_eq!(ler_conteudo(&fundo(300)).unwrap()[0].itens.len(), 1);
    let t = Instant::now();
    for n in [510, 3000, 100_000] {
        assert!(ler_conteudo(&fundo(n)).unwrap_err().mensagem.contains("formato inesperado"), "{n}");
    }
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
}

#[test]
fn novidades_sem_fim_nao_travam() {
    let t = Instant::now();
    assert!(ler_novidades(&format!("<body>{}</body>", "Atividades 01/01 x ".repeat(40_000))).unwrap().is_empty());
    assert!(t.elapsed() < Duration::from_secs(5));
}

#[test]
fn algarismo_de_outro_alfabeto_nao_e_data() {
    let h = "<body>Atividades 28/10 Prova ०१/०२ x 14/10 Novo Tópico Avaliações</body>";
    let v = ler_novidades(h).unwrap();
    assert_eq!(v.iter().map(|n| n.data.as_str()).collect::<Vec<_>>(), ["28/10", "14/10"]);
    assert_eq!(v[0].texto, "Prova ०१/०२ x");
    assert!(ler_novidades("<body>Atividades ०१/०२ x Avaliações</body>").unwrap().is_empty());
    let f = "<table><tr><td>०१/०९/२०२६</td><td>2 Falta(s)</td></tr></table>";
    assert!(ler_frequencia(f).unwrap().is_none());
}

#[test]
fn aninhamento_disfarcado_tambem_e_recusado_na_hora() {
    let t = Instant::now();
    let casos = [
        "<div></i>".repeat(200_000),
        "<i><div></i>".repeat(100_000),
        "<inventada>".repeat(200_000),
        // a cada 4 KB, um comentário raso esconde o quanto a página já desceu
        format!("{}</body><!-- x -->", "<div>".repeat(800)).repeat(200),
        // o navegador recria as formatações abertas em cada parágrafo: pouco texto vira árvore gigante
        format!("<p>{}</p>{}", (0..400).map(|i| format!("<b id={i}>")).collect::<String>(), "<p>x</p>".repeat(100_000)),
    ];
    for (i, c) in casos.iter().enumerate() {
        assert!(ler_conteudo(&format!("<html><body>{c}")).is_err(), "caso {i}");
    }
    assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
}
