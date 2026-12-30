//! Confere os leitores contra o SIGAA real, com a conta do `.env` da raiz (fora do git).
//! Só lê. Mostra contagens e estrutura: nunca senha, nome, matrícula, nota ou HTML.
use sigaa::cliente::{Sessao, cliente_http};
use sigaa::erro::Erro;

fn ok<T>(nome: &str, r: Result<T, Erro>, f: impl Fn(&T) -> String) -> Option<T> {
    match r {
        Ok(v) => {
            println!("ok    {nome}: {}", f(&v));
            Some(v)
        }
        Err(e) => {
            println!("FALHA {nome}: {:?} {}", e.tipo, e.mensagem);
            None
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let env = std::fs::read_to_string(".env").unwrap_or_default();
    let v = |k: &str| {
        let l = env.lines().find_map(|l| l.trim_start_matches('\u{feff}').strip_prefix(k)?.strip_prefix('='));
        l.unwrap_or_default().trim().to_string()
    };
    let (u, s) = (v("SIGAA_USUARIO"), v("SIGAA_SENHA"));
    if u.is_empty() || s.is_empty() {
        println!("Preencha SIGAA_USUARIO e SIGAA_SENHA no .env.");
        return;
    }
    let http = cliente_http(false).expect("cliente");
    // uma tentativa só: senha errada não é repetida
    let Some(sessao) = ok("login", Sessao::entrar(http, &u, &s).await, |_| String::new()) else { return };
    let d = ok("dados", sessao.dados().await, |d| {
        let a = &d.aluno;
        let vazios: Vec<&str> = [
            ("nome", &a.nome),
            ("matricula", &a.matricula),
            ("curso", &a.curso),
            ("campus", &a.campus),
            ("status", &a.status),
            ("entrada", &a.entrada),
            ("mc", &a.mc),
            ("ira", &a.ira),
            ("semestre", &a.semestre),
            ("integralizado", &a.integralizado),
            ("ch_pendente", &a.ch_pendente),
        ]
        .into_iter()
        .filter(|(_, v)| v.is_empty())
        .map(|(k, _)| k)
        .collect();
        format!(
            "{} turmas, {} encerradas, {} tarefas, {} semestres no histórico, foto {}, campos vazios {vazios:?}, códigos {:?}",
            d.turmas.len(),
            d.encerradas.len(),
            d.tarefas.len(),
            d.historico.len(),
            a.foto.is_some(),
            d.turmas.iter().map(|t| (&t.codigo, &t.periodo)).collect::<Vec<_>>()
        )
    });
    let sem = ok("semestres", sessao.semestres().await, |s| {
        format!("{:?}", s.semestres.iter().map(|x| (&x.semestre, x.turmas.len())).collect::<Vec<_>>())
    });
    // uma turma em andamento ou, nas férias, a primeira que houver
    let turma = d
        .as_ref()
        .and_then(|d| d.turmas.first().or(d.encerradas.first()).cloned())
        .or_else(|| sem.and_then(|s| s.semestres.into_iter().flat_map(|x| x.turmas).next()));
    if let Some(t) = turma {
        let det = ok("detalhe", sessao.detalhe(&t.id).await, |d| {
            format!(
                "frequência {:?}, avaliações {}, andamento {}, tópicos {:?}, novidades {}, professores {}",
                d.frequencia.as_ref().map(|f| (f.dias.len(), !f.aulas_ch.is_empty(), !f.pct_ch.is_empty())),
                d.avaliacoes.is_some(),
                d.andamento.is_some(),
                d.topicos.as_ref().map(Vec::len),
                d.novidades.len(),
                d.professores.len()
            )
        });
        let ids = det
            .iter()
            .flat_map(|d| d.topicos.iter().flatten())
            .flat_map(|p| &p.itens)
            .filter_map(|i| i.arquivo.as_ref());
        for id in ids.take(2) {
            ok("arquivo", sessao.arquivo(&t.id, id).await, |a| {
                format!(
                    "{} KB, {}, nome {}, PDF {}",
                    a.corpo.len() / 1024,
                    a.mime,
                    a.nome.is_some(),
                    a.corpo.starts_with(b"%PDF")
                )
            });
        }
        use sigaa::tipos::SecaoTurma::*;
        ok(
            "extras",
            sessao.extras(&t.id, &[Participantes, Plano, Avaliacoes, Noticias, Tarefas, Programa]).await,
            |x| {
                format!(
                    "participantes {:?}, plano {:?}, avaliações {:?}, notícias {:?}, tarefas {:?}, programa {:?}",
                    x.participantes.as_ref().map(|p| (p.docentes.len(), p.discentes.len())),
                    x.plano.as_ref().map(|p| (p.metodologia.is_some(), p.cronograma.len(), p.basicas.len())),
                    x.avaliacoes.as_ref().map(Vec::len),
                    x.noticias.as_ref().map(Vec::len),
                    x.tarefas.as_ref().map(Vec::len),
                    x.programa.as_ref().map(|p| (p.componente.is_some(), p.ementa.is_some()))
                )
            },
        );
    }
    ok("dados pessoais", sessao.dados_pessoais().await, |p| {
        format!("{:?}", p.secoes.iter().map(|s| (&s.titulo, s.campos.len())).collect::<Vec<_>>())
    });
    ok("horas", sessao.horas().await, |h| format!("{h:?}"));
    sessao.encerrar();
}
