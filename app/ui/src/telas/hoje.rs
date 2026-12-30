use crate::estado::{App, app};
use crate::pecas::*;
use crate::rotas::{Rota, Secao};
use crate::util::*;
use leptos::prelude::*;
use sigaa::agenda::*;
use sigaa::calculo::*;
use sigaa::contrato::Guardado;
use sigaa::tipos::*;
use time::Duration;

#[component]
pub fn Hoje() -> impl IntoView {
    let a = app();
    let topo = move || {
        let (d, m) = a.agora.get();
        let g = a.guardado.get().unwrap_or_default();
        let nome = nome_proprio(&g.dados.aluno.nome);
        let primeiro = nome.split(' ').next().unwrap_or_default().to_string();
        let tem_aviso = g.dados.turmas.iter().any(|t| t.aviso.is_some());
        view! {
            <div class="topo">
                <div>
                    <h1>{saudacao(m)}{(!primeiro.is_empty()).then(|| view! { ","<br/>{primeiro} })}</h1>
                    <p class="sub">{dia_por_extenso(d)}</p>
                </div>
                <div class="redondos">
                    <button class="bt" aria-label="Atualizar dados" disabled=move || a.carregando.get() on:click=move |_| a.atualizar(true)>
                        {move || if a.carregando.get() { view! { <span class="gira"></span> }.into_any() } else { view! { <Icone d=ATUALIZAR/> }.into_any() }}
                    </button>
                    <Elo para=Rota::Avisos class="bt" rotulo="Avisos"><Icone d=SINO/>{tem_aviso.then(|| view! { <span class="pt"></span> })}</Elo>
                    <Elo para=Rota::Perfil class="bt f" rotulo="Perfil"><Foto foto=g.dados.aluno.foto.clone() nome=nome/></Elo>
                </div>
            </div>
        }
    };
    let corpo = move || {
        match a.guardado.get() {
        Some(g) if g.dados.turmas.is_empty() => fim_do_semestre(g).into_any(),
        Some(g) => dia(a, g).into_any(),
        None => match a.erro.get() {
            Some(e) => view! {
                <div class="aviso-falta"><u></u><p><b>"Não deu para carregar seus dados."</b><br/><span class="sub">{e.mensagem}</span></p></div>
                <button class="cta2" on:click=move |_| a.atualizar(false)>"Tentar de novo"</button>
            }.into_any(),
            None => view! { <Buscando texto="Buscando seus dados no SIGAA…"/> }.into_any(),
        },
    }
    };
    view! { {topo}<Fora/>{corpo}{move || atualizado(&a)} }
}

fn atualizado(a: &App) -> Option<impl IntoView + use<>> {
    let q = a.guardado.with(|g| g.as_ref().map_or(0, |g| g.atualizado_em));
    let abrindo = a.abrindo.with(|x| x.len());
    (q > 0).then(|| {
        let resto = if abrindo > 0 {
            format!(" Abrindo mais {}…", plural(abrindo as i64, "turma", "turmas"))
        } else {
            String::new()
        };
        view! { <p class="sub peq" style="margin-top:22px">"Dados do SIGAA de "{quando(q)}"."{resto}</p> }
    })
}

fn fim_do_semestre(g: Guardado) -> impl IntoView {
    let atual = g.dados.aluno.semestre.clone();
    let semestre = g.dados.ultimo.as_ref().map_or(atual.clone(), |u| u.semestre.clone());
    let ts: Vec<Turma> = g.dados.todas().cloned().collect();
    if ts.is_empty() {
        return view! { <div class="agora">"Tudo em branco"<strong>{format!("Nenhuma turma em {atual}")}</strong>"Quando a matrícula entrar no SIGAA, as aulas aparecem aqui."</div> }.into_any();
    }
    let det = |t: &Turma| g.detalhes.iter().find(|d| d.turma_id == t.id);
    let ns: Vec<f64> = ts.iter().filter_map(|t| numero(&t.notas.as_ref()?.resultado)).collect();
    let ps: Vec<f64> = ts.iter().filter_map(|t| presenca(det(t)?)).collect();
    let ap =
        ts.iter().filter(|t| t.notas.as_ref().is_some_and(|n| n.situacao.to_uppercase().starts_with("APROV"))).count();
    let resumo: Vec<String> = [
        media(&ns).map(|m| format!("Média {}", br(m, 1))),
        (ap > 0).then(|| format!("{ap} de {} aprovadas", ts.len())),
        media(&ps).map(|p| format!("{}% de presença", br(p, 0))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let novo = (semestre != atual).then(|| view! { <p class="sub" style="margin-top:14px">{format!("O SIGAA já está em {atual}, ainda sem turmas suas. Elas aparecem aqui quando a matrícula entrar.")}</p> });
    let linhas = ts.into_iter().map(|t| {
        let n = t.notas.clone().unwrap_or_default();
        let f = faltas(&t, g.detalhes.iter().find(|d| d.turma_id == t.id)).map(|f| plural(f as i64, "falta", "faltas"));
        let sub = [(!n.situacao.is_empty()).then(|| frase(&n.situacao)), f].into_iter().flatten().collect::<Vec<_>>().join(", ");
        view! {
            <Elo para=da_materia(&t.id)><Sig turma=t.clone()/><div style="flex:1"><b>{t.nome}</b><div class="sub peq">{sub}</div></div><em class="res">{n.resultado}</em></Elo>
        }
    }).collect_view();
    view! {
        <div class="agora">"Boas férias!"<strong>{format!("O semestre {semestre} terminou")}</strong>{resumo.join(", ")}</div>
        {novo}
        <h2>"Suas matérias"</h2>
        <div class="legenda">{linhas}</div>
    }.into_any()
}

fn dia(a: App, g: Guardado) -> impl IntoView {
    let (d, m) = a.agora.get();
    let horas = a.horas();
    let ts = g.dados.turmas.clone();
    let agora = aula_agora(&ts, &horas, d, m).map(|x| {
        let turma = x.turma.clone();
        let feitos = (x.passados as usize * 10 / x.duracao.max(1) as usize).min(10);
        let falta = x.duracao - x.passados;
        let onde = if turma.local.is_empty() { "Agora".to_string() } else { format!("Agora em {}", turma.local) };
        let (passados, duracao) = (x.passados, x.duracao);
        view! {
            <Elo para=da_materia(&turma.id) class="agora">
                {onde}<strong>{turma.nome}</strong>
                <div class="passos" aria-label=format!("{passados} de {duracao} minutos")>
                    {(0..10).map(|i| view! { <b class:f=i < feitos></b> }).collect_view()}
                </div>
                {if falta == 1 { "Falta 1 minuto".to_string() } else { format!("Faltam {falta} minutos") }}" para acabar"
            </Elo>
        }
    });
    // a matéria com menos folga, se já estiver no limite de uma noite de aulas ou se houver falta lançada
    let risco = ts
        .iter()
        .filter_map(|t| {
            let x = g.detalhes.iter().find(|x| x.turma_id == t.id)?;
            Some((faltas_restantes(t, x)?, t.clone()))
        })
        .min_by_key(|(r, _)| *r);
    let risco = risco.map(|(r, t)| {
        let texto = if r < 0 { format!("{}: as faltas passaram do limite.", t.nome) }
            else if r == 1 { format!("{}: resta 1 falta.", t.nome) }
            else { format!("{}: restam {r} faltas.", t.nome) };
        view! {
            <Elo para=da_materia(&t.id) class="aviso-falta"><u></u><p><b>{texto}</b><br/><span class="sub">"É a matéria com menos folga. Cada aula do dia conta uma falta."</span></p></Elo>
        }
    });
    let aulas = aulas_do_dia(&ts, d);
    let titulo = match (aulas.first(), aulas.last()) {
        (Some((x, _)), Some((y, _))) if x.turno == y.turno => match x.turno {
            Turno::Manha => "Sua manhã",
            Turno::Tarde => "Sua tarde",
            Turno::Noite => "Sua noite",
        },
        _ => "Suas aulas",
    };
    let vazio = aulas.is_empty().then(|| {
        let prox = (1..=7)
            .map(|i| d + Duration::days(i))
            .find_map(|x| aulas_do_dia(&ts, x).first().map(|(_, t)| (x, t.nome.clone())));
        let t = prox
            .map(|(x, n)| format!(" Próxima: {n}, {} ({}).", NOMES[dia_semana(x) as usize].to_lowercase(), dia_mes(x)));
        view! { <Vazio texto=format!("Sem aula hoje.{}", t.unwrap_or_default())/> }
    });
    let linhas = aulas.iter().map(|(v, t)| {
        let t = (*t).clone();
        let h = hora_da_vaga(&horas, *v);
        let rotulo = h.map_or_else(|| format!("{}ª", v.aula), |h| h.inicio.clone());
        let fim = h.and_then(|h| minutos(&h.fim));
        let em_curso = h.and_then(|h| minutos(&h.inicio)).zip(fim).is_some_and(|(i, f)| (i..f).contains(&m));
        let sub = [(!t.local.is_empty()).then(|| t.local.clone()), h.is_none().then(|| v.turno.nome().into()), em_curso.then(|| "em andamento".into())];
        let sub = sub.into_iter().flatten().collect::<Vec<String>>().join(", ");
        view! {
            <div class="linha"><time>{rotulo}</time>
                <Elo para=da_materia(&t.id) class=if fim.is_some_and(|f| f <= m) { "aula foi" } else { "aula" } style=cor_css(&t)><b>{t.nome.clone()}</b><span>{sub}</span></Elo>
            </div>
        }
    }).collect_view();
    let proximas: Vec<Tarefa> = g.dados.tarefas.iter().filter(|t| !vencido(&t.prazo, d, m)).take(3).cloned().collect();
    let sem_proximas = proximas.is_empty().then(|| view! { <Vazio texto="Nenhuma atividade com prazo agora."/> });
    view! {
        {agora}{risco}
        <h2>{titulo}</h2>{linhas}{vazio}
        <h2>"Próximas atividades"</h2>
        {proximas.into_iter().map(|t| view! { <Prazo tarefa=t/> }).collect_view()}{sem_proximas}
        <Elo para=Rota::Entregas class="cta2 sec">"Ver todas"</Elo>
    }
}

#[component]
pub fn Avisos() -> impl IntoView {
    let a = app();
    let lista = move || {
        let g = a.guardado.get().unwrap_or_default();
        let mut v = vec![];
        for t in g.dados.todas() {
            if let Some(x) = &t.aviso {
                v.push((t.clone(), x.data.clone(), x.texto.clone()));
            }
        }
        for t in g.dados.todas() {
            for n in g.detalhes.iter().filter(|d| d.turma_id == t.id).flat_map(|d| &d.novidades) {
                if !v.iter().any(|(y, dia, x)| y.id == t.id && *dia == n.data && *x == n.texto) {
                    v.push((t.clone(), n.data.clone(), n.texto.clone()));
                }
            }
        }
        if v.is_empty() {
            return view! { <Vazio texto="Nenhum aviso nas suas turmas."/> }.into_any();
        }
        v.into_iter().map(|(t, dia, texto)| view! {
            <Elo para=Rota::Materia(t.id.clone(), Secao::Aulas) style="display:block">{mural(cor(&t), format!("{}, {dia}", t.nome), texto, String::new())}</Elo>
        }).collect_view().into_any()
    };
    view! {
        <Voltar para=Rota::Hoje nome="Hoje"/>
        <h1>"Avisos"</h1><p class="sub">"Do SIGAA e dos seus professores."</p>
        <Fora/><div style="margin-top:22px">{lista}</div>
    }
}
