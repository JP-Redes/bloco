use sigaa::tipos::*;
use sigaa::turma::*;

const KEY: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn foto_so_no_formato_esperado() {
    let ok = Some(FotoRef { id: "1234567".into(), key: KEY.into() });
    assert_eq!(ler_foto(Some(&format!("/shared/verFoto?idFoto=1234567&amp;key={KEY}"))), ok);
    assert_eq!(ler_foto(Some(&format!("/shared/verFoto?idFoto=1234567&key={KEY}"))), ok);
    assert_eq!(ler_foto(None), None);
    for ruim in [
        "",
        "/outra?idFoto=1&key=0123456789",
        "/shared/verFoto?idFoto=abc&key=0123456789",
        "/shared/verFoto?idFoto=1&key=../x",
    ] {
        assert_eq!(ler_foto(Some(ruim)), None, "{ruim}");
    }
}

#[test]
fn participantes() {
    let p = ler_participantes(include_str!("paginas/participantes.html")).unwrap();
    assert_eq!(
        p.docentes,
        [Docente {
            nome: "PROFESSOR EXEMPLO DA SILVA".into(),
            departamento: Some("CAMPUS SOMBRIO".into()),
            formacao: Some("MESTRE".into()),
            usuario: Some("prof.exemplo".into()),
            email: Some("prof@exemplo.org".into()),
            foto: Some(FotoRef { id: "1000001".into(), key: KEY.into() }),
        }]
    );
    assert_eq!(p.discentes.len(), 2);
    assert_eq!(
        p.discentes[0],
        Discente {
            nome: "MARIA SOUZA LIMA".into(),
            curso: Some("REDES/CAMPUS SOMBRIO".into()),
            matricula: Some("2024000001".into()),
            usuario: Some("maria.lima".into()),
            email: Some("maria@exemplo.org".into()),
            foto: Some(FotoRef { id: "2000001".into(), key: KEY.into() }),
        }
    );
    assert_eq!(p.discentes[1].matricula.as_deref(), Some("2024000002"));
    assert_eq!(p.discentes[1].foto.as_ref().unwrap().id, "2000002");
    assert_eq!(ler_participantes("<body>nada</body>").unwrap(), Participantes::default());
}

#[test]
fn plano_de_ensino() {
    let p = ler_plano(include_str!("paginas/plano.html")).unwrap();
    assert_eq!(p.metodologia.as_deref(), Some("Aulas expositivas e práticas."));
    assert_eq!(p.avaliacao.as_deref(), Some("Duas provas e um trabalho."));
    assert_eq!(p.atendimento.as_deref(), Some("Terças, das 17h às 18h45."));
    let c: Vec<_> = p.cronograma.iter().map(|c| (c.inicio.as_str(), c.descricao.as_str())).collect();
    assert_eq!(c, [("04/08/2026", "Introdução"), ("11/08/2026", "Cabeamento metálico")]);
    assert_eq!(
        p.avaliacoes,
        [DataAvaliacao { data: "29/09/2026".into(), hora: String::new(), descricao: "Avaliação 01".into() }]
    );
    assert_eq!(p.basicas, [Referencia { tipo: "Livro".into(), descricao: "AUTOR, A. Redes. 2006.".into() }]);
    assert_eq!(p.complementares.len(), 2);
    assert_eq!(p.complementares[1].tipo, "Artigo");
}

#[test]
fn avaliacoes_noticias_e_tarefas() {
    let a = ler_datas_avaliacao("<table><tr><th>Data</th><th>Hora</th><th>Descrição</th><th></th></tr><tr><td>29/09/2026</td><td>19h00</td><td>Avaliação 01</td><td><a>ver</a></td></tr></table>").unwrap();
    assert_eq!(
        a,
        [DataAvaliacao { data: "29/09/2026".into(), hora: "19h00".into(), descricao: "Avaliação 01".into() }]
    );
    let n = ler_noticias("<table><tr><th>Título</th><th>Data</th><th></th></tr><tr><td>Viagem Técnica</td><td>03/11/2026</td><td></td></tr></table>").unwrap();
    assert_eq!(n, [Noticia { titulo: "Viagem Técnica".into(), data: "03/11/2026".into() }]);
    let t = ler_tarefas_turma("<table><tr><th></th><th>Título</th><th>Período de Entrega</th><th>Possui Nota</th><th>Envios</th><th></th></tr>
    <tr><td></td><td>Trabalho final</td><td>de 30/11/2026 às 00h00 a 30/11/2026 às 23h59</td><td>Não</td><td>4</td><td></td></tr>
    <tr><td></td><td>Lista 2</td><td>de 01/10/2026 a 05/10/2026</td><td>Sim</td><td>0</td><td></td></tr></table>").unwrap();
    assert_eq!(
        t.iter().map(|t| (t.titulo.as_str(), t.nota, t.envios)).collect::<Vec<_>>(),
        [("Trabalho final", false, 4), ("Lista 2", true, 0)]
    );
    assert!(ler_noticias("<body>Nenhum item foi encontrado</body>").unwrap().is_empty());
}
