#[path = "../../sigaa/tests/cliente/falso.rs"]
#[allow(dead_code)]
mod falso;
use falso::{Est, subir};
use nucleo::arquivos::{limpar, nome_e_tipo};
use nucleo::avisar::{JaAvisado, entregas, mudancas};
use nucleo::*;
use sigaa::agenda::{Marcacao, TipoMarcacao};
use sigaa::cliente::{Prazos, TipoDocumento};
use sigaa::contrato::*;
use sigaa::erro::{Resultado, TipoErro};
use sigaa::tipos::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use time::macros::date;

const MINUTO: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Mem(Mutex<Option<String>>);
impl Cofre for Mem {
    fn guardar(&self, v: &str) -> Resultado<()> {
        *self.0.lock().unwrap() = Some(v.into());
        Ok(())
    }
    fn ler(&self) -> Resultado<Option<String>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn apagar(&self) -> Resultado<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

struct Pasta(PathBuf);
impl Pasta {
    fn nova() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!(
            "bloco-teste-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn abrir(p: &Pasta, base: &str, cofre: Arc<dyn Cofre>) -> Nucleo {
    let t = Duration::from_secs(5);
    let c = Config {
        base: base.into(),
        permitir_http: true,
        prazos: Prazos { pagina: t, login: t, arquivo: t },
        ..Config::nova(p.0.join("dados"), p.0.join("cache"), "0.1.0")
    };
    Nucleo::novo(c, cofre).unwrap()
}
async fn pronto() -> (Pasta, String, Est, Arc<Mem>, Nucleo) {
    let (b, e) = subir().await;
    let (p, m) = (Pasta::nova(), Arc::new(Mem::default()));
    let n = abrir(&p, &b, m.clone());
    (p, b, e, m, n)
}
fn marcacao(titulo: &str, data: &str) -> Marcacao {
    Marcacao {
        id: titulo.into(),
        titulo: titulo.into(),
        data: data.into(),
        hora: None,
        tipo: TipoMarcacao::Prova,
        turma_id: None,
        feito: false,
    }
}
fn tudo_que_foi_gravado(p: &Pasta) -> String {
    std::fs::read_dir(p.0.join("dados"))
        .unwrap()
        .flatten()
        .map(|e| std::fs::read_to_string(e.path()).unwrap())
        .collect()
}

#[tokio::test]
async fn copia_local_sobrevive_e_some_ao_sair() {
    let (p, b, _e, m, n) = pronto().await;
    assert!(!n.iniciar().conta);
    n.entrar("maria", "certa", false).await.unwrap();
    assert_eq!(n.dados().await.unwrap().dados.turmas.len(), 2);
    n.detalhe("redes").await.unwrap();
    n.gravar_pessoal(Pessoal { marcacoes: vec![marcacao("Prova", "2026-11-18")], ..Default::default() }).unwrap();
    assert!(!tudo_que_foi_gravado(&p).contains("certa") && !tudo_que_foi_gravado(&p).contains("maria\""));

    let n = abrir(&p, &b, m.clone());
    let i = n.iniciar();
    let g = i.guardado.unwrap();
    assert!(i.conta && i.salva.is_none() && g.detalhes.len() == 1 && g.atualizado_em > 0);
    assert_eq!(n.dados().await.unwrap_err().tipo, TipoErro::SessaoExpirada, "sem senha salva, pede login");

    n.sair();
    let i = abrir(&p, &b, m.clone()).iniciar();
    assert!(!i.conta && i.guardado.is_none() && i.pessoal.marcacoes.is_empty());
    n.entrar("outra", "certa", false).await.unwrap();
    assert!(n.pessoal().marcacoes.is_empty(), "marcação é de cada conta");
    n.entrar("MARIA ", "certa", false).await.unwrap();
    assert_eq!(n.pessoal().marcacoes.len(), 1, "voltou para a mesma conta");
}

#[tokio::test]
async fn hora_das_aulas_espera_a_matricula() {
    let (_p, _b, e, _m, n) = pronto().await;
    n.entrar("maria", "certa", false).await.unwrap();
    e.lock().unwrap().ferias = true;
    let g = n.dados().await.unwrap();
    n.detalhe(&g.dados.ultimo.unwrap().turmas[0].id).await.unwrap();
    assert!(n.horas().await.unwrap().is_empty());
    let g = n.iniciar().guardado.unwrap();
    assert_eq!(
        (g.horas_de.as_str(), g.detalhes.len()),
        ("", 1),
        "não conta como tentativa; o último semestre fica salvo"
    );
    e.lock().unwrap().ferias = false;
    n.dados().await.unwrap();
    n.horas().await.unwrap();
    assert_eq!(n.iniciar().guardado.unwrap().horas_de, "2026.2");
}

#[tokio::test]
async fn senha_salva_renova_a_sessao_uma_vez() {
    let (_p, _b, e, m, n) = pronto().await;
    n.entrar("maria", "certa", true).await.unwrap();
    assert_eq!(n.iniciar().salva.as_deref(), Some("maria"));
    let logins = |e: &Est| e.lock().unwrap().pedidos.iter().filter(|p| p.contains("logar.do")).count();
    e.lock().unwrap().expirada = true;
    assert!(n.dados().await.is_err());
    assert_eq!(logins(&e), 2, "tentou entrar de novo uma única vez");
    e.lock().unwrap().expirada = false;
    assert!(n.dados().await.is_ok());

    // senha trocada no SIGAA: a salva é recusada uma vez, apagada e nunca reenviada
    *m.0.lock().unwrap() = Some(r#"{"usuario":"maria","senha":"velha"}"#.into());
    e.lock().unwrap().expirada = true;
    assert_eq!(n.dados().await.unwrap_err().tipo, TipoErro::Credenciais);
    let antes = logins(&e);
    assert_eq!(n.dados().await.unwrap_err().tipo, TipoErro::SessaoExpirada);
    assert_eq!((logins(&e), n.iniciar().salva), (antes, None));
}

#[tokio::test]
async fn sair_durante_a_carga_descarta_a_resposta() {
    let (p, _b, e, _m, n) = pronto().await;
    n.entrar("maria", "certa", true).await.unwrap();
    e.lock().unwrap().demora_ms = 300;
    let n = Arc::new(n);
    let a = n.clone();
    let h = tokio::spawn(async move { a.dados().await.map(|_| ()) });
    tokio::time::sleep(Duration::from_millis(100)).await;
    n.sair();
    assert_eq!(h.await.unwrap().unwrap_err().tipo, TipoErro::Cancelado);
    assert!(!p.0.join("dados/guardado.json").exists());
    assert_eq!(n.dados().await.unwrap_err().tipo, TipoErro::Cancelado, "a senha salva não reabre a conta sozinha");
    e.lock().unwrap().demora_ms = 0;
    n.entrar_salva().await.unwrap();
    assert!(n.dados().await.is_ok());
}

#[tokio::test]
async fn muitas_senhas_erradas_param_de_ir_ao_sigaa() {
    let (_p, _b, e, _m, n) = pronto().await;
    for _ in 0..5 {
        assert_eq!(n.entrar("maria", "errada", false).await.unwrap_err().tipo, TipoErro::Credenciais);
    }
    let antes = e.lock().unwrap().pedidos.len();
    assert_eq!(n.entrar("maria", "certa", false).await.unwrap_err().tipo, TipoErro::Outro);
    assert_eq!(e.lock().unwrap().pedidos.len(), antes);
}

#[tokio::test]
async fn arquivos_no_cache() {
    let (p, _b, _e, _m, n) = pronto().await;
    n.entrar("maria", "certa", false).await.unwrap();
    let a = n.baixar("redes", "ABCDEF012345", "../../Aula: 1").await.unwrap();
    let raiz = p.0.join("cache/arquivos");
    assert!(a.caminho.starts_with(&raiz) && a.caminho.components().all(|c| c.as_os_str() != ".."));
    assert_eq!(
        (a.caminho.file_name().unwrap().to_str().unwrap(), a.mime.as_str()),
        ("_.._Aula_ 1.pdf", "application/pdf")
    );
    assert!(matches!(n.documento(TipoDocumento::Vinculo).await.unwrap(), DocumentoPronto::Pdf(_)));
    limpar(&raiz, false);
    assert!(a.caminho.exists(), "o recente fica");
    n.sair();
    assert!(!raiz.exists());
}

#[test]
fn nomes_de_arquivo() {
    let f = |t: &str, o: Option<&str>, m: &str| nome_e_tipo(t, o, m);
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(f("Aula 1.PDF", None, "application/octet-stream"), s("Aula 1.PDF", "application/pdf"));
    assert_eq!(f("1. Introdução", None, "image/png"), s("1. Introdução.png", "image/png"));
    assert_eq!(f("Aula 1.2", Some("x.docx"), ""), s("Aula 1.2.docx", nome_e_tipo("a.docx", None, "").1.as_str()));
    assert_eq!(f("..", None, ""), s("arquivo", "application/octet-stream"));
    assert_eq!(f("Vídeo", Some("sem"), "video/mp4"), s("Vídeo.mp4", "video/mp4"));
}

#[test]
fn versoes_e_links() {
    use std::cmp::Ordering::*;
    assert_eq!(
        (comparar_versoes("0.10.1", "0.9.3"), comparar_versoes("v1.0.0", "1.0"), comparar_versoes("0.1.0", "0.2.0")),
        (Greater, Equal, Less)
    );
    assert!(link_confiavel("https://github.com/JP-Redes/bloco/releases/download/v0.2.0/bloco-v0.2.0.apk"));
    for ruim in [
        "https://github.com/outro/bloco/releases/x.apk",
        "http://github.com/JP-Redes/bloco/releases/x.apk",
        "https://github.com/JP-Redes/bloco/releases/../../../outro/x.apk",
        "https://github.com.mau.br/JP-Redes/bloco/releases/x",
        "https://github.com/JP-Redes/bloco/releases/a?b#c",
    ] {
        assert!(!link_confiavel(ruim), "{ruim}");
    }
}

fn leitura(local: &str, n: u32) -> Guardado {
    let t = Turma { id: "r".into(), nome: "Redes".into(), local: local.into(), ..Default::default() };
    let f = Frequencia {
        aulas_ch: "72".into(),
        dias: vec![DiaFrequencia { data: "01/09".into(), situacao: String::new(), faltas: n }],
        ..Default::default()
    };
    Guardado {
        dados: Dados { turmas: vec![t], ..Default::default() },
        detalhes: vec![DetalheTurma { turma_id: "r".into(), frequencia: Some(f), ..Default::default() }],
        ..Default::default()
    }
}

#[test]
fn avisos_de_falta_e_sala() {
    let p = Preferencias { avisar_faltas: true, avisar_sala: true, ..Default::default() };
    let mut ja = JaAvisado::default();
    let (a, b) = (leitura("Lab 35", 10), leitura("Lab 36", 14));
    assert!(mudancas(&a, &a, &p, &mut ja).is_empty(), "longe do limite de 18");
    let v = mudancas(&a, &b, &p, &mut ja);
    assert_eq!(
        v.iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(),
        ["Redes: agora em Lab 36 (antes, Lab 35).", "Redes: restam 4 faltas."]
    );
    assert!(mudancas(&b, &b, &p, &mut ja).is_empty(), "não repete");
    assert_eq!(mudancas(&b, &leitura("Lab 36", 18), &p, &mut ja)[0].texto, "Redes: você não pode mais faltar.");
    assert!(mudancas(&a, &b, &Preferencias::default(), &mut JaAvisado::default()).is_empty());
}

#[test]
fn lembretes_de_entrega() {
    let t = |id: &str, prazo: &str| Tarefa {
        id: id.into(),
        nome: id.into(),
        turma: "Redes".into(),
        prazo: prazo.into(),
        ..Default::default()
    };
    let g = Guardado {
        dados: Dados {
            tarefas: vec![
                t("a", "30/11/2026 23:59"),
                t("b", "30/11/2026"),
                t("feita", "01/12/2026"),
                t("velha", "01/11/2026"),
            ],
            ..Default::default()
        },
        ..Default::default()
    };
    let p = Pessoal {
        marcacoes: vec![marcacao("Estudar", "2026-12-02")],
        feitas: ["feita".to_string()].into(),
        ..Default::default()
    };
    let v = entregas(&g, &p, date!(2026 - 11 - 18), 600);
    let r: Vec<_> = v.iter().map(|x| (x.quando.as_str(), x.titulo.as_str())).collect();
    assert_eq!(r, [("2026-11-30T08:00", "2 para hoje, 30/11"), ("2026-12-02T08:00", "Hoje, 02/12")]);
    assert_eq!(entregas(&g, &p, date!(2026 - 11 - 30), 600).len(), 1, "às 10 h o aviso de hoje já passou");
}

#[tokio::test]
async fn segundo_plano_so_com_senha_salva() {
    let (_p, _b, e, _m, n) = pronto().await;
    let pref = Preferencias { avisar_faltas: true, ..Default::default() };
    n.entrar("maria", "certa", false).await.unwrap();
    assert!(n.gravar_preferencias(&pref).is_err());
    n.entrar("maria", "certa", true).await.unwrap();
    n.gravar_preferencias(&pref).unwrap();
    n.dados().await.unwrap();
    assert!(n.verificar(MINUTO).await.unwrap().is_empty(), "2 faltas de 18");
    n.sair();
    let antes = e.lock().unwrap().pedidos.len();
    assert!(n.verificar(MINUTO).await.unwrap().is_empty());
    assert_eq!(e.lock().unwrap().pedidos.len(), antes, "depois de sair não consulta nada");
}

#[tokio::test]
async fn so_a_foto_do_aluno_fica_no_aparelho() {
    let (p, b, e, m, n) = pronto().await;
    let arquivo = p.0.join("dados/foto.bin");
    let buscas = || e.lock().unwrap().pedidos.iter().filter(|x| x.contains("verFoto")).count();
    n.entrar("maria", "certa", false).await.unwrap();
    let minha = n.dados().await.unwrap().dados.aluno.foto.expect("o portal falso tem foto");
    let colega = FotoRef { id: "2000001".into(), key: minha.key.clone() };
    n.foto(colega.clone()).await.unwrap();
    assert!(!arquivo.exists(), "foto de colega não é gravada");
    n.foto(minha.clone()).await.unwrap();
    assert!(arquivo.exists());

    // app reaberto, sem senha salva e sem sessão: a foto vem do aparelho
    let antes = buscas();
    let n = abrir(&p, &b, m.clone());
    let f = n.foto(minha.clone()).await.unwrap();
    assert_eq!((f.corpo.as_slice(), f.mime.as_str(), buscas()), (&b"png"[..], "image/png", antes));
    assert!(n.foto(colega).await.is_err(), "a do colega precisa do SIGAA");

    // arquivo de outra foto (ou estragado) não serve
    std::fs::write(&arquivo, b"999 image/png\nvelha").unwrap();
    n.entrar("maria", "certa", false).await.unwrap();
    assert_eq!(n.foto(minha).await.unwrap().corpo, b"png");
    assert_eq!(buscas(), antes + 1);

    n.sair();
    assert!(!arquivo.exists(), "sair apaga a foto");
}

#[tokio::test]
async fn sair_durante_o_login_nao_reabre_a_conta() {
    let (p, _b, e, m, n) = pronto().await;
    n.entrar("maria", "certa", false).await.unwrap();
    e.lock().unwrap().demora_ms = 200;
    let n = Arc::new(n);
    let a = n.clone();
    let h = tokio::spawn(async move { a.entrar("maria", "certa", true).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    n.sair();
    assert_eq!(h.await.unwrap().unwrap_err().tipo, TipoErro::Cancelado);
    assert!(!n.iniciar().conta && !p.0.join("dados/conta.json").exists());
    assert!(m.0.lock().unwrap().is_none(), "a senha também não fica");

    // o mesmo com a senha salva; ela já estava no aparelho e continua
    e.lock().unwrap().demora_ms = 0;
    n.entrar("maria", "certa", true).await.unwrap();
    e.lock().unwrap().demora_ms = 200;
    let a = n.clone();
    let h = tokio::spawn(async move { a.entrar_salva().await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    n.sair();
    assert_eq!(h.await.unwrap().unwrap_err().tipo, TipoErro::Cancelado);
    assert!(!n.iniciar().conta && m.0.lock().unwrap().is_some());
}

/// Cofre que não consegue gravar.
struct Quebrado;
impl Cofre for Quebrado {
    fn guardar(&self, _v: &str) -> Resultado<()> {
        Err(sigaa::erro::Erro::novo(TipoErro::Outro, "cofre"))
    }
    fn ler(&self) -> Resultado<Option<String>> {
        Ok(None)
    }
    fn apagar(&self) -> Resultado<()> {
        Ok(())
    }
}

#[tokio::test]
async fn senha_que_nao_salva_nao_troca_a_conta() {
    let (b, _e) = subir().await;
    let p = Pasta::nova();
    let n = abrir(&p, &b, Arc::new(Quebrado));
    assert!(n.entrar("maria", "certa", false).await.unwrap(), "conta nova");
    assert!(!n.entrar("maria", "certa", false).await.unwrap(), "a mesma conta");
    let conta = std::fs::read(p.0.join("dados/conta.json")).unwrap();
    assert!(n.entrar("joana", "certa", true).await.is_err());
    assert_eq!(std::fs::read(p.0.join("dados/conta.json")).unwrap(), conta);
    assert!(n.dados().await.is_ok(), "a sessão de antes continua");
}

/// A verificação com o app fechado usa outro `Nucleo` na mesma pasta: sair na tela precisa valer para os dois.
#[tokio::test]
async fn sair_vale_para_a_verificacao_em_andamento() {
    for outra_conta in [false, true] {
        let (p, b, e, m, tela) = pronto().await;
        tela.entrar("maria", "certa", true).await.unwrap();
        tela.gravar_preferencias(&Preferencias { avisar_faltas: true, avisar_sala: true, ..Default::default() })
            .unwrap();
        tela.dados().await.unwrap();
        e.lock().unwrap().sala = Some("Lab 9".into());
        let fundo = abrir(&p, &b, m.clone());
        e.lock().unwrap().demora_ms = 60;
        let h = tokio::spawn(async move { fundo.verificar(MINUTO).await });
        tokio::time::sleep(Duration::from_millis(500)).await;
        tela.sair();
        if outra_conta {
            tela.entrar("joana", "certa", false).await.unwrap();
        }
        assert_eq!(h.await.unwrap().unwrap_err().tipo, TipoErro::Cancelado, "nenhum aviso");
        for nome in ["guardado.json", "avisado.json"] {
            assert!(!p.0.join("dados").join(nome).exists(), "{nome} voltou");
        }
        assert!(abrir(&p, &b, m.clone()).iniciar().guardado.is_none());
    }
}

#[tokio::test]
async fn copia_local_de_outra_conta_nao_e_mostrada() {
    let (p, b, _e, m, n) = pronto().await;
    n.entrar("maria", "certa", false).await.unwrap();
    n.dados().await.unwrap();
    let copia = p.0.join("dados/guardado.json");
    let da_maria = std::fs::read(&copia).unwrap();
    // a 1.0.0 gravava sem dizer de quem era
    let v: serde_json::Value = serde_json::from_slice(&da_maria).unwrap();
    std::fs::write(&copia, v["guardado"].to_string()).unwrap();
    assert_eq!(abrir(&p, &b, m.clone()).iniciar().guardado.unwrap().dados.turmas.len(), 2);

    n.entrar("joana", "certa", false).await.unwrap();
    std::fs::write(&copia, da_maria).unwrap();
    let i = abrir(&p, &b, m.clone()).iniciar();
    assert!(i.conta && i.guardado.is_none());
}

#[tokio::test]
async fn turma_que_falha_nao_perde_a_mudanca_de_sala() {
    let (_p, _b, e, _m, n) = pronto().await;
    n.entrar("maria", "certa", true).await.unwrap();
    n.gravar_preferencias(&Preferencias { avisar_faltas: true, avisar_sala: true, ..Default::default() }).unwrap();
    n.dados().await.unwrap();
    e.lock().unwrap().sala = Some("Lab 9".into());
    // o prazo acaba depois da lista de turmas e antes dos detalhes
    e.lock().unwrap().demora_ms = 150;
    let v = n.verificar(Duration::from_millis(1500)).await.unwrap();
    assert_eq!(v.iter().filter(|x| x.titulo == "Mudança de sala").count(), 2, "{v:?}");
    e.lock().unwrap().demora_ms = 0;
    assert!(n.verificar(MINUTO).await.unwrap().is_empty(), "não repete");
}
