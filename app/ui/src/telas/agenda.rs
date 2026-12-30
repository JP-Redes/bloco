use crate::estado::{App, app};
use crate::pecas::*;
use crate::util::*;
use leptos::prelude::*;
use sigaa::agenda::*;
use sigaa::tipos::*;
use time::{Date, Duration};

/// Prazos do SIGAA e marcações do aluno num dia.
fn compromissos(a: &App, d: Date) -> usize {
    let prazos = a.guardado.with(|g| g.as_ref().map_or(0, |g| prazos_do_dia(&g.dados.tarefas, d).len()));
    prazos + a.pessoal.with(|p| p.marcacoes.iter().filter(|m| m.data == iso(d)).count())
}
fn rotulo_do_dia(d: Date, aulas: usize, itens: usize) -> String {
    let mut t = format!("{}, {} de {}", NOMES[dia_semana(d) as usize], d.day(), MESES[d.month() as usize - 1]);
    if aulas > 0 {
        t += &format!(", {}", plural(aulas as i64, "matéria", "matérias"));
    }
    if itens > 0 {
        t += &format!(", {}", plural(itens as i64, "compromisso", "compromissos"));
    }
    t
}

#[component]
pub fn Semana() -> impl IntoView {
    let a = app();
    let turmas =
        Memo::new(move |_| a.guardado.with(|g| g.as_ref().map(|g| g.dados.turmas.clone()).unwrap_or_default()));
    let sem_grade = move || turmas.with(|ts| ts.iter().all(|t| t.horarios.is_empty()));
    // sem aulas a grade da semana fica vazia: abre no mês
    let mes = Memo::new(move |_| a.ver_mes.get().unwrap_or_else(sem_grade));
    let hoje = Memo::new(move |_| a.agora.get().0);
    // primeiro dia do que está à vista: dentro do mesmo período, escolher um dia não anima nada
    let periodo = Memo::new(move |_| {
        let d = a.dia.get();
        (mes.get(), if mes.get() { primeiro_do_mes(d) } else { segunda_da_semana(d) })
    });
    let andar = move |passos: i64| {
        let d = a.dia.get_untracked();
        a.dia.set(if mes.get_untracked() {
            // no mês de hoje abre em hoje; nos outros, no dia 1
            let p = outro_mes(d, passos as i32);
            let h = hoje.get_untracked();
            if primeiro_do_mes(h) == p { h } else { p }
        } else {
            d + Duration::days(7 * passos)
        });
    };

    let toque = StoredValue::new(None::<(f64, f64)>);
    let ponto = |t: Option<web_sys::Touch>| t.map(|t| (t.client_x() as f64, t.client_y() as f64));
    let soltou = move |e: leptos::ev::TouchEvent| {
        let (Some((x, y)), Some((x2, y2))) = (toque.get_value(), ponto(e.changed_touches().get(0))) else { return };
        toque.set_value(None);
        let (dx, dy) = (x2 - x, y2 - y);
        if dx.abs() > 56.0 && dx.abs() > dy.abs() * 1.8 {
            andar(if dx < 0.0 { 1 } else { -1 });
        }
    };

    let topo = move || {
        let (no_mes, ini) = periodo.get();
        let (nome, ano) = if no_mes {
            (frase(MESES[ini.month() as usize - 1]), ini.year().to_string())
        } else {
            let fim = ini + Duration::days(6);
            (format!("{} a {}", dia_mes(ini), dia_mes(fim)), fim.year().to_string())
        };
        let (antes, depois) =
            if no_mes { ("Mês anterior", "Próximo mês") } else { ("Semana anterior", "Próxima semana") };
        view! {
            <div class="semnav">
                <button class="bt" aria-label=antes on:click=move |_| andar(-1)><Icone d=SETA/></button>
                <b aria-live="polite">{nome}<small>{ano}</small></b>
                <button class="bt" aria-label=depois on:click=move |_| andar(1)><Icone d=SETA_DIREITA/></button>
            </div>
        }
    };
    let antes = StoredValue::new(None::<(bool, Date)>);
    let grade = move || {
        let p = periodo.get();
        let classe = match antes.get_value() {
            Some((m, d)) if m == p.0 && d < p.1 => "quadro vai",
            Some((m, d)) if m == p.0 && d > p.1 => "quadro vem",
            Some((m, _)) if m != p.0 => "quadro abre",
            _ => "quadro",
        };
        antes.set_value(Some(p));
        let corpo = if p.0 {
            view! { <Mes primeiro=p.1 turmas=turmas hoje=hoje/> }.into_any()
        } else {
            view! { <Grade segunda=p.1 turmas=turmas hoje=hoje/> }.into_any()
        };
        view! { <div class=classe>{corpo}</div> }
    };
    let do_dia = move || {
        let sel = a.dia.get();
        let ts = turmas.get();
        let horas = a.horas();
        let prazos: Vec<Tarefa> = a.guardado.with(|g| {
            g.as_ref().map(|g| prazos_do_dia(&g.dados.tarefas, sel).into_iter().cloned().collect()).unwrap_or_default()
        });
        let mut meus: Vec<Marcacao> =
            a.pessoal.with(|p| p.marcacoes.iter().filter(|m| m.data == iso(sel)).cloned().collect());
        ordenar(&mut meus);
        // aulas seguidas da mesma matéria viram uma linha
        let mut aulas: Vec<(Turma, Vaga, Vaga)> = vec![];
        for (v, t) in aulas_do_dia(&ts, sel) {
            match aulas.last_mut() {
                Some((x, _, fim)) if x.id == t.id && fim.turno == v.turno => *fim = v,
                _ => aulas.push((t.clone(), v, v)),
            }
        }
        let nada = (prazos.is_empty() && meus.is_empty() && aulas.is_empty())
            .then(|| view! { <Vazio texto="Nada marcado para este dia."/> });
        let aulas = aulas.into_iter().map(|(t, de, ate)| {
            let h = match (hora_da_vaga(&horas, de), hora_da_vaga(&horas, ate)) {
                (Some(i), Some(f)) => format!("{} às {}", i.inicio, f.fim),
                _ if de == ate => format!("{}ª aula, {}", de.aula, de.turno.nome().to_lowercase()),
                _ => format!("{}ª à {}ª aula, {}", de.aula, ate.aula, de.turno.nome().to_lowercase()),
            };
            let sub = if t.local.is_empty() { h } else { format!("{h}, {}", t.local) };
            view! { <Elo para=da_materia(&t.id) class="aula solta" style=cor_css(&t)><b>{t.nome.clone()}</b><span>{sub}</span></Elo> }
        }).collect_view();
        let hoje = hoje.get();
        let quando = match (sel - hoje).whole_days() {
            0 => "Hoje, ",
            1 => "Amanhã, ",
            -1 => "Ontem, ",
            _ => "",
        };
        view! {
            <div class="dia-topo">
                <h2>{format!("{quando}{}, {}", if quando.is_empty() { NOMES[dia_semana(sel) as usize].to_string() } else { NOMES[dia_semana(sel) as usize].to_lowercase() }, dia_mes(sel))}</h2>
                {(sel != hoje).then(|| view! { <button class="chip" on:click=move |_| a.dia.set(hoje)>"Hoje"</button> })}
            </div>
            <div class="do-dia">
                {aulas}
                {prazos.into_iter().map(|t| view! { <Prazo tarefa=t/> }).collect_view()}
                {meus.into_iter().map(|m| view! { <Marca marcacao=m/> }).collect_view()}{nada}
            </div>
        }
    };
    let quem = move || {
        let g = a.guardado.get().unwrap_or_default();
        (!g.dados.turmas.is_empty()).then(|| view! {
            <h2>"Quem é quem"</h2>
            <div class="legenda">{g.dados.turmas.iter().cloned().map(|t| {
                let p = g.detalhes.iter().find(|d| d.turma_id == t.id).map(|d| d.professores.iter().map(|p| nome_proprio(p)).collect::<Vec<_>>().join(", "));
                view! { <Elo para=da_materia(&t.id)><Sig turma=t.clone()/><div><b>{t.nome.clone()}</b><div class="sub peq">{p.unwrap_or_default()}</div></div></Elo> }
            }).collect_view()}</div>
        })
    };
    let modo = move |nome: &'static str, valor: bool| {
        view! {
            <button class:on=move || mes.get() == valor aria-pressed=move || (mes.get() == valor).to_string()
                on:click=move |_| a.ver_mes.set(Some(valor))>{nome}</button>
        }
    };
    view! {
        <div class="topo">
            <h1>{move || if mes.get() { "Mês" } else { "Semana" }}</h1>
            <div class="seg dois" role="group" aria-label="Ver por">{modo("Semana", false)}{modo("Mês", true)}</div>
        </div>
        {topo}
        <div on:touchstart=move |e| toque.set_value(ponto(e.touches().get(0))) on:touchend=soltou
            on:touchcancel=move |_| toque.set_value(None)>{grade}</div>
        {move || sem_grade().then(|| view! { <p class="sub peq sem">"Sem aulas por enquanto. Quando a matrícula entrar no SIGAA, elas aparecem aqui."</p> })}
        {do_dia}<NovaMarcacao/>{quem}
    }
}

/// O mês em blocos: bolinhas são aulas, na cor da matéria; o quadrado vermelho é prazo ou marcação.
#[component]
fn Mes(primeiro: Date, turmas: Memo<Vec<Turma>>, hoje: Memo<Date>) -> impl IntoView {
    let a = app();
    let dias = semanas_do_mes(primeiro).into_iter().map(|d| {
        let conteudo = move || {
            let mut cores: Vec<(String, &'static str)> = vec![];
            turmas.with(|ts| {
                for (_, t) in aulas_do_dia(ts, d) {
                    if !cores.iter().any(|(id, _)| *id == t.id) {
                        cores.push((t.id.clone(), cor(t)));
                    }
                }
            });
            (cores, compromissos(&a, d))
        };
        let rotulo = move || {
            let (c, n) = conteudo();
            rotulo_do_dia(d, c.len(), n)
        };
        view! {
            <button class="md" class:fora=d.month() != primeiro.month() class:hoje=move || hoje.get() == d
                class:sel=move || a.dia.get() == d aria-label=rotulo aria-pressed=move || (a.dia.get() == d).to_string()
                on:click=move |_| a.dia.set(d)>
                {d.day()}
                <span>{move || {
                    let (c, n) = conteudo();
                    view! {
                        {c.into_iter().take(3).map(|(_, cor)| view! { <i style=format!("background:{cor}")></i> }).collect_view()}
                        {(n > 0).then(|| view! { <i class="p"></i> })}
                    }
                }}</span>
            </button>
        }
    }).collect_view();
    view! {
        <div class="mes">
            {[1, 2, 3, 4, 5, 6, 0].map(|i| view! { <small aria-hidden="true">{DIAS[i]}</small> }).collect_view()}
            {dias}
        </div>
        <p class="chave" style="margin-top:12px">{move || turmas.with(|t| !t.is_empty()).then(|| view! { <span><i class="bola"></i>"aula"</span> })}<span><i class="bola p"></i>"prazo ou marcação"</span></p>
    }
}

/// A grade de aulas da semana. Sem aulas, só os dias.
#[component]
fn Grade(segunda: Date, turmas: Memo<Vec<Turma>>, hoje: Memo<Date>) -> impl IntoView {
    let a = app();
    let domingo = segunda + Duration::days(6);
    // o domingo só ocupa espaço quando tem algo, ou quando sobra lugar
    let colunas = Memo::new(move |_| {
        let vazia = turmas.with(|ts| ts.iter().all(|t| t.horarios.is_empty()));
        let tem = compromissos(&a, domingo) > 0 || turmas.with(|ts| !aulas_do_dia(ts, domingo).is_empty());
        if vazia || tem || a.dia.get() == domingo { 7 } else { 6 }
    });
    move || {
        let n = colunas.get();
        let dias: Vec<Date> = (0..n).map(|i| segunda + Duration::days(i)).collect();
        let ts = turmas.get();
        let horas = a.horas();
        // uma linha para cada aula que existe na semana de alguma turma
        let mut vagas: Vec<Vaga> = ts
            .iter()
            .flat_map(|t| &t.horarios)
            .flat_map(|h| h.aulas.iter().map(|x| Vaga { turno: h.turno, aula: *x }))
            .collect();
        vagas.sort();
        vagas.dedup();
        let cab = dias.iter().map(|d| {
            let d = *d;
            let itens = move || compromissos(&a, d);
            view! {
                <button class="d" class:sel=move || a.dia.get() == d class:hoje=move || hoje.get() == d
                    aria-label=move || rotulo_do_dia(d, 0, itens()) aria-pressed=move || (a.dia.get() == d).to_string()
                    on:click=move |_| a.dia.set(d)>{DIAS[dia_semana(d) as usize]}<small>{d.day()}</small>
                    {move || (itens() > 0).then(|| view! { <i class="bola p"></i> })}</button>
            }
        }).collect_view();
        let mut anterior = None;
        let linhas = vagas.iter().map(|v| {
            let turno = (anterior != Some(v.turno)).then(|| v.turno.nome());
            anterior = Some(v.turno);
            let rotulo = match hora_da_vaga(&horas, *v) {
                Some(h) => h.inicio.clone().into_any(),
                None => view! { {format!("{}ª", v.aula)}<br/>{turno} }.into_any(),
            };
            let celulas = dias.iter().map(|d| {
                let c: Vec<&Turma> = ts.iter().filter(|t| vagas_no_dia(t, *d).contains(v)).collect();
                if c.is_empty() {
                    return view! { <div class="vago"></div> }.into_any();
                }
                let c = c.into_iter().cloned().map(|t| view! {
                    <Elo para=da_materia(&t.id) class="cel" style=cor_css(&t) rotulo=format!("{}, {}", t.nome, t.local)>{sigla(&t.nome)}<small>{t.local.replace("Laboratório", "Lab")}</small></Elo>
                }).collect_view();
                view! { <div class="duas">{c}</div> }.into_any()
            }).collect_view();
            view! { <div class="h">{rotulo}</div>{celulas} }
        }).collect_view();
        let com_hora = !vagas.is_empty();
        let forma = format!(
            "grid-template-columns:{}repeat({n},1fr);grid-template-rows:52px;grid-auto-rows:{}px",
            if com_hora { "40px " } else { "" },
            if vagas.len() > 6 { 64 } else { 84 }
        );
        view! { <div class="dias" style=forma>{com_hora.then(|| view! { <div></div> })}{cab}{linhas}</div> }
    }
}

#[component]
pub fn Entregas() -> impl IntoView {
    let a = app();
    let sigaa = move || {
        let mut l: Vec<(Option<Date>, Tarefa)> = a.guardado.with(|g| {
            g.as_ref()
                .map(|g| g.dados.tarefas.iter().map(|t| (ler_prazo(&t.prazo).map(|p| p.0), t.clone())).collect())
                .unwrap_or_default()
        });
        l.sort_by_key(|(d, _)| d.unwrap_or(Date::MAX));
        if l.is_empty() {
            return view! { <p class="sub" style="margin-top:22px">"Nenhuma atividade com prazo agora."</p> }
                .into_any();
        }
        let mut mes = None;
        l.into_iter()
            .map(|(d, t)| {
                let m = d.map(|d| (d.year(), d.month() as usize));
                let titulo = (mes != Some(m)).then(|| m.map_or("Sem data".to_string(), |(_, m)| frase(MESES[m - 1])));
                mes = Some(m);
                view! { {titulo.map(|t| view! { <h2>{t}</h2> })}<Prazo tarefa=t/> }
            })
            .collect_view()
            .into_any()
    };
    let minhas = move || {
        let mut l = a.pessoal.with(|p| p.marcacoes.clone());
        ordenar(&mut l);
        if l.is_empty() {
            return view! { <Vazio texto="Você ainda não marcou nada."/> }.into_any();
        }
        l.into_iter().map(|m| view! { <Marca marcacao=m/> }).collect_view().into_any()
    };
    view! {
        <h1>"Entregas"</h1><p class="sub">"Marque o que já foi enviado."</p>
        {sigaa}<h2>"Minhas marcações"</h2>{minhas}<NovaMarcacao/>
        <p class="sub peq" style="margin-top:12px">"As marcações e o \"feito\" ficam salvos só neste aparelho. Eles não enviam nada para o SIGAA."</p>
    }
}
