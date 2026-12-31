mod falso;
use falso::{Est, subir};
use sigaa::cliente::*;
use sigaa::erro::{Erro, TipoErro};
use sigaa::tipos::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

async fn entrar(base: &str, senha: &str) -> Result<Sessao, Erro> {
    let p = Prazos { pagina: Duration::from_secs(3), login: Duration::from_secs(3), arquivo: Duration::from_secs(3) };
    Sessao::entrar_em(cliente_http(true).unwrap(), base, p, "maria", senha).await
}
async fn pronta() -> (Sessao, Est) {
    let (b, e) = subir().await;
    (entrar(&b, "certa").await.unwrap(), e)
}
fn tipo<T>(r: Result<T, Erro>) -> TipoErro {
    r.err().expect("devia falhar").tipo
}

#[tokio::test]
async fn login() {
    let (b, e) = subir().await;
    assert!(entrar(&b, "certa").await.is_ok());
    let erro = entrar(&b, "segredo123").await.err().unwrap();
    assert_eq!(erro.tipo, TipoErro::Credenciais);
    assert!(!format!("{erro:?}").contains("segredo123"));
    assert!(e.lock().unwrap().pedidos.iter().all(|p| !p.contains("segredo123")), "senha só no corpo");
}

#[tokio::test]
async fn manutencao_com_status_200_nao_recebe_a_senha() {
    let (b, e) = subir().await;
    e.lock().unwrap().manutencao = true;
    assert_eq!(tipo(entrar(&b, "certa").await), TipoErro::ForaDoAr);
    assert!(e.lock().unwrap().corpos.iter().all(|c| c.is_empty()));
    let http = cliente_http(true).unwrap();
    assert!(!sigaa_no_ar(&http, &b).await.unwrap());
    e.lock().unwrap().manutencao = false;
    assert!(sigaa_no_ar(&http, &b).await.unwrap());
    assert_eq!(tipo(sigaa_no_ar(&http, "http://127.0.0.1:1").await), TipoErro::SemInternet);
}

#[tokio::test]
async fn nao_sai_do_sigaa() {
    let (b, e) = subir().await;
    let (outro, visto) = subir().await;
    e.lock().unwrap().desvio = Some(format!("{outro}/roubo"));
    assert_eq!(tipo(entrar(&b, "certa").await), TipoErro::Outro);
    assert!(visto.lock().unwrap().pedidos.is_empty());
    e.lock().unwrap().desvio = Some("/sigaa/logar.do".into());
    assert!(entrar(&b, "certa").await.is_err(), "redirecionamento em círculo termina");
    // o cliente do app só aceita HTTPS
    assert!(sigaa_no_ar(&cliente_http(false).unwrap(), &b).await.is_err());
}

#[tokio::test]
async fn dados_e_semestres() {
    let (s, e) = pronta().await;
    let d = s.dados().await.unwrap();
    assert_eq!(d.aluno.semestre, "2026.2");
    assert_eq!(d.turmas.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["redes", "banco-de-dados"]);
    assert_eq!(d.encerradas.iter().map(|t| t.nome.as_str()).collect::<Vec<_>>(), ["Ética"]);
    assert_eq!(d.historico.len(), 2);
    let sem = s.semestres().await.unwrap();
    assert_eq!(
        sem.semestres.iter().map(|x| (x.semestre.as_str(), x.turmas.len())).collect::<Vec<_>>(),
        [("2026.2", 3), ("2026.1", 1)]
    );
    let velha = s.detalhe(&sem.semestres[1].turmas[0].id).await.unwrap();
    assert_eq!(velha.topicos.unwrap()[0].titulo, "Aula da turma 9");
    // notas fora do ar: o resto continua, com o histórico de antes
    e.lock().unwrap().sem_notas = true;
    let d = s.dados().await.unwrap();
    assert_eq!((d.turmas.len(), d.historico.len()), (2, 2));
}

#[tokio::test]
async fn entre_semestres_mostra_o_ultimo() {
    let (s, e) = pronta().await;
    assert!(s.dados().await.unwrap().ultimo.is_none());
    e.lock().unwrap().ferias = true;
    let d = s.dados().await.unwrap();
    assert_eq!((d.aluno.semestre.as_str(), d.turmas.len(), d.encerradas.len()), ("2027.1", 0, 0));
    let u = d.ultimo.as_ref().unwrap();
    assert_eq!((u.semestre.as_str(), u.turmas.len()), ("2026.2", 2));
    assert!(u.turmas.iter().all(|t| t.encerrada));
    assert_eq!(s.detalhe(&u.turmas[0].id).await.unwrap().topicos.unwrap()[0].titulo, "Aula da turma 1");
}

#[tokio::test]
async fn chamadas_juntas_nao_misturam_turmas() {
    let (s, e) = pronta().await;
    e.lock().unwrap().demora_ms = 5;
    let s = Arc::new(s);
    let mut v = vec![];
    for i in 0..6 {
        let s = s.clone();
        let (id, n) = if i % 2 == 0 { ("redes", "1") } else { ("banco-de-dados", "2") };
        v.push(tokio::spawn(async move {
            let d = s.detalhe(id).await.unwrap();
            assert_eq!(d.topicos.unwrap()[0].titulo, format!("Aula da turma {n}"));
            assert_eq!(d.avaliacoes.unwrap().av1, format!("{n},0"));
            assert_eq!(d.frequencia.unwrap().dias[0].faltas, 2);
            assert_eq!(d.professores, ["PROFESSOR EXEMPLO DA SILVA"]);
            let x = s.extras(id, &[SecaoTurma::Noticias]).await.unwrap();
            assert_eq!(x.noticias.unwrap()[0].titulo, format!("Da turma {n}"));
        }));
    }
    for h in v {
        h.await.unwrap();
    }
    assert_eq!(e.lock().unwrap().maximo, 1, "um pedido por vez");
}

#[tokio::test]
async fn secao_que_falha_nao_derruba_as_outras() {
    let (s, e) = pronta().await;
    e.lock().unwrap().sem_plano = true;
    let x = s.extras("redes", &[SecaoTurma::Plano, SecaoTurma::Participantes]).await.unwrap();
    assert!(x.plano.is_none() && x.participantes.unwrap().discentes.len() == 2);
    assert_eq!(tipo(s.extras("redes", &[SecaoTurma::Plano]).await), TipoErro::ForaDoAr);
    assert_eq!(tipo(s.detalhe("de-outro-aluno").await), TipoErro::NaoEncontrado);
}

#[tokio::test]
async fn sessao_expirada() {
    let (s, e) = pronta().await;
    s.dados().await.unwrap();
    e.lock().unwrap().expirada = true;
    assert_eq!(tipo(s.dados().await), TipoErro::SessaoExpirada);
    assert_eq!(tipo(s.detalhe("redes").await), TipoErro::SessaoExpirada);
    assert_eq!(tipo(s.extras("redes", &[SecaoTurma::Plano]).await), TipoErro::SessaoExpirada);
}

#[tokio::test]
async fn sair_para_tudo_na_hora() {
    let (s, e) = pronta().await;
    s.dados().await.unwrap();
    e.lock().unwrap().demora_ms = 2500;
    let s = Arc::new(s);
    let (a, b) = (s.clone(), s.clone());
    let (a, b) = (
        tokio::spawn(async move { tipo(a.detalhe("redes").await) }),
        tokio::spawn(async move { tipo(b.dados().await) }),
    );
    tokio::time::sleep(Duration::from_millis(200)).await;
    let t = Instant::now();
    s.encerrar();
    assert_eq!((a.await.unwrap(), b.await.unwrap()), (TipoErro::Cancelado, TipoErro::Cancelado));
    assert!(t.elapsed() < Duration::from_millis(1000));
    let n = e.lock().unwrap().pedidos.len();
    assert_eq!(tipo(s.dados().await), TipoErro::Cancelado);
    assert_eq!(e.lock().unwrap().pedidos.len(), n, "nenhum pedido depois de sair");
}

#[tokio::test]
async fn sigaa_lento_tem_prazo() {
    let (b, e) = subir().await;
    e.lock().unwrap().demora_ms = 1500;
    let p = Prazos {
        pagina: Duration::from_millis(300),
        login: Duration::from_millis(300),
        arquivo: Duration::from_millis(300),
    };
    let r = Sessao::entrar_em(cliente_http(true).unwrap(), &b, p, "maria", "certa").await;
    assert_eq!(tipo(r), TipoErro::Demorou);
}

#[tokio::test]
async fn arquivos_documentos_e_foto() {
    let (s, _e) = pronta().await;
    let a = s.arquivo("redes", "ABCDEF012345").await.unwrap();
    assert_eq!((a.mime.as_str(), a.nome.as_deref()), ("application/pdf", Some("../../Aula 1.pdf")));
    assert!(a.corpo.starts_with(b"%PDF-"));
    assert_eq!(tipo(s.arquivo("redes", "NAOEXISTE999").await), TipoErro::NaoEncontrado);
    assert_eq!(tipo(s.arquivo("redes", "'},x").await), TipoErro::NaoEncontrado);

    assert!(matches!(s.documento(TipoDocumento::Vinculo).await.unwrap(), Documento::Pdf(_)));
    assert_eq!(s.documento(TipoDocumento::Frequencia).await.err().unwrap().mensagem, "Prazo encerrado.");
    let Documento::Html(h) = s.documento(TipoDocumento::Comprovante).await.unwrap() else { panic!() };
    assert!(h.contains("Comprovante de Solicitações") && !h.contains("<script"));

    assert_eq!(s.dados_pessoais().await.unwrap().secoes.len(), 3);
    let f = FotoRef { id: "123".into(), key: "0123456789abcdef".into() };
    assert_eq!(s.foto(&f).await.unwrap().corpo, b"png");
    assert!(s.foto(&FotoRef { id: "../1".into(), key: f.key }).await.is_err());
}

fn grade(ter: &str, qua: &str) -> String {
    let l = |h: &str, t: &str, q: &str| {
        format!("<tr><td>{h}</td><td>---</td><td>{t}</td><td>{q}</td><td>---</td><td>---</td><td>---</td></tr>")
    };
    format!(
        "<table><tr><th>Horários</th><th>Seg</th><th>Ter</th><th>Qua</th><th>Qui</th><th>Sex</th><th>Sáb</th></tr>{}{}{}</table>",
        l("08:00 - 08:50", "---", "---"),
        l("18:40 - 19:30", ter, qua),
        l("19:30 - 20:20", ter, qua)
    )
}

#[tokio::test]
async fn horas_so_quando_a_grade_bate_com_as_turmas() {
    let (s, e) = pronta().await;
    assert_eq!(s.horas().await.unwrap(), None, "sem o item no menu");
    e.lock().unwrap().grade = Some(grade("R1", "B1"));
    let h = s.horas().await.unwrap().unwrap();
    let r: Vec<_> = h.iter().map(|x| (x.turno, x.aula, x.inicio.as_str())).collect();
    assert_eq!(r, [(Turno::Manha, 1, "08:00"), (Turno::Noite, 1, "18:40"), (Turno::Noite, 2, "19:30")]);
    e.lock().unwrap().grade = Some(grade("R1", "---"));
    assert_eq!(s.horas().await.unwrap(), None, "grade que não bate não vale");
    let ids = "<table><tr><td>18:40 - 19:30</td><td><span id=\"2N1\">---</span></td></tr></table>";
    e.lock().unwrap().grade = Some(ids.into());
    assert_eq!(s.horas().await.unwrap().unwrap()[0].inicio, "18:40", "o id da célula diz qual aula é");
    e.lock().unwrap().grade = Some("<p>outro formato</p>".into());
    assert_eq!(s.horas().await.unwrap(), None);
}

#[tokio::test]
async fn texto_do_professor_nao_parece_sessao_expirada_nem_menu() {
    let (s, e) = pronta().await;
    let falso = r##"<p>Entrar no Sistema: <a href="https://sig.ifc.edu.br/sigaa/verTelaLogin.do">logar.do user.login</a></p>
<a href="#" onclick="jsfcljs(document.getElementById('formMenu'),{'item':'item','id':'forjado'},'')">Frequência</a>"##;
    e.lock().unwrap().do_professor.insert("1".into(), falso.into());
    let d = s.detalhe("redes").await.unwrap();
    assert_eq!(d.frequencia.unwrap().aulas_ch, "72");
    assert!(e.lock().unwrap().corpos.iter().all(|c| !c.contains("forjado")), "o link do menu vale mais que o do texto");
}
