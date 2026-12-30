use crate::estado::{App, Folha, app};
use crate::pecas::*;
use crate::rotas::{Rota, Secao};
use crate::util::*;
use crate::{demo, ponte};
use leptos::prelude::*;
use leptos::task::spawn_local;
use sigaa::calculo::*;
use sigaa::contrato::{Aberto, Modo};
use sigaa::tipos::*;

#[component]
pub fn Materia(id: String, secao: Secao) -> impl IntoView {
    let a = app();
    a.pedir_turma(&id);
    let i = id.clone();
    let cabeca = move || {
        let Some(t) = a.turma(&i) else {
            return view! { <Vazio texto="Esta turma mudou de lugar no SIGAA. Volte e abra de novo pela lista."/> }
                .into_any();
        };
        let d = a.detalhe(&i);
        let profs =
            d.map(|d| d.professores.iter().map(|p| nome_proprio(p)).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        let junta = |v: [String; 3]| v.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        let enc = if t.encerrada { "turma encerrada" } else { "" };
        view! {
            <h1 style="font-size:32px">{t.nome.clone()}</h1>
            <p class="sub">{junta([profs, t.local.clone(), String::new()])}</p>
            <p class="sub peq">{junta([t.codigo.clone(), t.dias.clone(), enc.into()])}</p>
            {(!t.periodo.is_empty()).then(|| view! { <p class="sub peq">"De "{t.periodo.replace('–', "a")}</p> })}
        }
        .into_any()
    };
    let i = id.clone();
    let abas = Secao::TODAS.map(|(s, _, n)| {
        let i = i.clone();
        view! { <button class=if s == secao { "on" } else { "" } aria-pressed=(s == secao).to_string() on:click=move |_| a.ir(Rota::Materia(i.clone(), s))>{n}</button> }
    });
    let corpo = match secao {
        Secao::Presenca => view! { <Presenca id=id/> }.into_any(),
        Secao::Aulas => view! { <Aulas id=id/> }.into_any(),
        Secao::Plano => view! { <Plano id=id/> }.into_any(),
        Secao::Turma => view! { <Gente id=id/> }.into_any(),
    };
    view! { <Voltar para=Rota::Materias nome="Matérias"/>{cabeca}<div class="seg q4">{abas}</div>{corpo} }
}

/// Enquanto a turma não abre: progresso ou o erro com "Tentar de novo".
fn espera(a: App, id: &str) -> AnyView {
    let i = id.to_string();
    match a.falhas.with(|f| f.get(id).cloned()) {
        Some(m) => view! {
            <p class="sub" style="margin-top:22px">{format!("Não deu para abrir esta turma agora. {m}")}</p>
            <button class="cta2 sec" on:click=move |_| a.tentar_turma(&i)>"Tentar de novo"</button>
        }
        .into_any(),
        None if a.abrindo.with(|x| x.contains(id)) => {
            view! { <Buscando texto="Abrindo a turma no SIGAA…"/> }.into_any()
        }
        None => view! { <p class="sub" style="margin-top:22px">"Ainda sem dados desta turma."</p> }.into_any(),
    }
}

#[component]
fn Presenca(id: String) -> impl IntoView {
    let a = app();
    move || {
        let t = a.turma(&id)?;
        let Some(d) = a.detalhe(&id) else {
            // sem abrir a turma ainda há as notas do histórico
            let n = t.notas.clone().unwrap_or_default();
            return Some(
                view! { {espera(a, &id)}{t.notas.is_some().then(|| view! { <h2>"Notas"</h2>{unidades(&n)} })} }
                    .into_any(),
            );
        };
        let av = d.avaliacoes.clone().unwrap_or_default();
        let n = t.notas.clone().unwrap_or_default();
        let lancadas = notas_lancadas(&av);
        let simula = !t.encerrada && !lancadas.is_empty() && lancadas.len() < 3;
        let i = id.clone();
        Some(
            view! {
                <h2>"Presença"</h2>{frequencia(a, &t, &d)}
                <h2>"Notas"</h2>
                {nota("AV1", "", av.av1)}{nota("AV2", "", av.av2)}{nota("AV3", "", av.av3)}
                {(!av.reposicao.is_empty()).then(|| nota("Reposição", "", av.reposicao))}
                {unidades(&n)}
                {simula.then(|| view! { <SimularNota id=i lancadas=lancadas/> })}
            }
            .into_any(),
        )
    }
}

fn unidades(n: &Notas) -> impl IntoView + use<> {
    let fim = !n.situacao.is_empty() || !n.resultado.is_empty();
    view! {
        {nota("Unidade 1", "", n.u1.clone())}{nota("Unidade 2", "", n.u2.clone())}
        {(!n.rec.is_empty()).then(|| nota("Recuperação", "", n.rec.clone()))}
        {fim.then(|| nota(if n.situacao.is_empty() { "Resultado".into() } else { frase(&n.situacao) }, "resultado final", n.resultado.clone()))}
    }
}

fn frequencia(a: App, t: &Turma, d: &DetalheTurma) -> AnyView {
    let Some(f) = d.frequencia.clone() else {
        return view! { <Vazio texto="O SIGAA ainda não tem frequência lançada."/> }.into_any();
    };
    let fal = faltas(t, Some(d)).unwrap_or(0) as usize;
    let quadro = aulas_previstas(d).zip(limite_faltas(d)).filter(|(n, _)| *n <= 400).map(|(total, limite)| {
        let total = total as usize;
        let reg = (numero(&f.aulas_registradas).unwrap_or(0.0) as usize).min(total);
        let id = t.id.clone();
        let sim = { let id = id.clone(); move || a.simuladas.with(|s| s.get(&id).cloned().unwrap_or_default()) };
        let encerrada = t.encerrada;
        let saldo = { let sim = sim.clone(); move || limite as i64 - fal as i64 - sim().iter().filter(|i| **i >= reg.max(fal)).count() as i64 };
        let (s1, s2, s3) = (saldo.clone(), saldo.clone(), saldo);
        let texto = move || match s3() {
            r if r < 0 => view! { "além do limite de faltas:"<br/>"reprovaria por frequência" }.into_any(),
            _ if encerrada => view! { "faltas de sobra"<br/>"no fim do semestre" }.into_any(),
            1 => view! { "falta que você"<br/>"ainda pode ter" }.into_any(),
            _ => view! { "faltas que você"<br/>"ainda pode ter" }.into_any(),
        };
        let quadrados = (0..total).map(|i| {
            if i < fal {
                return view! { <i class="q x"></i> }.into_any();
            }
            if i < reg || encerrada {
                return view! { <i class=if i < reg { "q v" } else { "q" }></i> }.into_any();
            }
            let (id, sim) = (id.clone(), sim.clone());
            let marcado = Memo::new(move |_| sim().contains(&i));
            view! {
                <button class="q" class:e=move || marcado.get() aria-label=format!("Simular falta na aula {}", i + 1) aria-pressed=move || marcado.get().to_string()
                    on:click=move |_| a.simuladas.update(|s| {
                        let v = s.entry(id.clone()).or_default();
                        if !v.remove(&i) { v.insert(i); }
                    })></button>
            }.into_any()
        }).collect_view();
        view! {
            <div class="saldo" class:ruim=move || s1() < 0><strong>{move || s2().abs()}</strong><span>{texto}</span></div>
            <div class="mosaico">{quadrados}</div>
            <div class="chave"><span><i class="q v"></i>"presente"</span><span><i class="q x"></i>"falta"</span><span><i class="q"></i>"por vir"</span>{(!encerrada).then(|| view! { <span><i class="q e"></i>"simulada"</span> })}</div>
            <p class="sub peq">{format!("Cada quadrado é uma aula, {total} no total. O limite é {limite} (25%).")}{(!encerrada).then_some(" Toque nas que vêm para testar uma falta.")}</p>
        }
    });
    let sem_quadro = quadro.is_none().then(|| view! { <Vazio texto="O SIGAA não mostrou a carga horária desta turma, então não dá para calcular o limite de faltas."/> });
    let com_sinal = |v: &str| if v.is_empty() { String::new() } else { format!("{v}%") };
    let ministradas = d
        .andamento
        .as_ref()
        .map(|x| format!("aulas ministradas: {} de {}", x.ministradas, x.total))
        .unwrap_or_default();
    let dias = f
        .dias
        .iter()
        .filter(|x| x.faltas > 0)
        .map(|x| nota(format!("Falta em {}", x.data), "", x.faltas.to_string()))
        .collect_view();
    view! {
        {quadro}{sem_quadro}
        {nota("Presença atual", "mínimo de 75%", com_sinal(&f.pct_ch))}
        {nota("Presenças registradas", ministradas, f.presencas.clone())}
        {nota("Faltas", "", fal.to_string())}{dias}
    }
    .into_any()
}

#[component]
fn SimularNota(id: String, lancadas: Vec<f64>) -> impl IntoView {
    let a = app();
    let k = lancadas.len() + 1;
    let (texto, saida) = match nota_necessaria(&lancadas) {
        Necessaria::Garantida => (format!("Você já tem média 7,0, mesmo com zero na AV{k}."), "0,0".into()),
        Necessaria::Nota(n) => (format!("Para ficar com média 7,0, a AV{k} precisa ser pelo menos"), br(n, 1)),
        Necessaria::Impossivel => (format!("Só com a AV{k} não dá para chegar à média 7,0."), "acima de 10".into()),
    };
    let i = id.clone();
    let valor = move || a.provas.with(|p| p.get(&i).copied().unwrap_or(7.0));
    let (v1, v2, v3) = (valor.clone(), valor.clone(), valor);
    view! {
        <div class="sim">
            <p>{texto}</p><output>{saida}</output>
            <label class="sub">"E se eu tirar "<b>{move || br(v1(), 1)}</b>"?"
                <input type="range" min="0" max="10" step="0.5" prop:value=move || v2().to_string() on:input=move |e| {
                    if let Ok(v) = event_target_value(&e).parse() { a.provas.update(|p| { p.insert(id.clone(), v); }); }
                }/>
            </label>
            <p aria-live="polite">{move || format!("Sua média seria {}.", br(media_com(&lancadas, v3()), 1))}</p>
            <p class="sub peq">"Estimativa: considera as avaliações com o mesmo peso."</p>
        </div>
    }
}

fn abrir(a: App, turma: String, it: ItemTopico, modo: Modo) {
    if a.demo.get_untracked() {
        return a.abrir_folha(Folha::Exemplo(it));
    }
    if a.ocupado.get_untracked().is_some() {
        return;
    }
    spawn_local(async move {
        if let Some(u) = it.url {
            if let Err(e) = ponte::abrir_link(&u).await {
                a.avisar(e.mensagem);
            }
            return;
        }
        let Some(id) = it.arquivo else { return };
        a.ocupado.set(Some(id.clone()));
        let r = ponte::material(&turma, &id, &it.titulo, modo).await;
        if a.ocupado.get_untracked().as_ref() != Some(&id) {
            return; // saiu da conta enquanto baixava
        }
        a.ocupado.set(None);
        match r {
            Ok(Aberto::Fora) => {}
            Ok(v) => a.abrir_folha(Folha::Visor { titulo: it.titulo, aberto: v }),
            Err(e) => a.avisar(e.mensagem),
        }
    });
}

fn material(a: App, turma: &str, it: ItemTopico) -> impl IntoView + use<> {
    let abre = it.url.is_some() || it.arquivo.is_some();
    let pdf = it.titulo.to_lowercase().ends_with(".pdf");
    let sub = match (&it.descricao, it.tipo) {
        (Some(d), TipoItem::Tarefa) => format!("Entrega: {d}"),
        (Some(d), _) => d.clone(),
        (None, TipoItem::Arquivo) => if pdf { "PDF" } else { "Arquivo" }.into(),
        (None, TipoItem::Video) => "Vídeo".into(),
        (None, TipoItem::Link) => "Link externo".into(),
        (None, TipoItem::Tarefa) => "Tarefa".into(),
        (None, TipoItem::Outro) => "Material".into(),
    };
    let (t1, i1, t2, i2) = (turma.to_string(), it.clone(), turma.to_string(), it.clone());
    let id = it.arquivo.clone();
    let baixa = it.arquivo.is_some().then(|| view! {
        <button class="bt" aria-label=format!("Baixar {}", it.titulo) disabled=move || a.ocupado.with(|o| o.is_some()) on:click=move |_| abrir(a, t2.clone(), i2.clone(), Modo::Salvar)>
            {move || if a.ocupado.with(|o| o.is_some() && *o == id) { view! { <span class="gira"></span> }.into_any() } else { "↓".into_any() }}
        </button>
    });
    view! {
        <div class="mtl">
            <button disabled=move || !abre || a.ocupado.with(|o| o.is_some()) style=if abre { "" } else { "opacity:1" } on:click=move |_| abrir(a, t1.clone(), i1.clone(), Modo::Abrir)>{it.titulo.clone()}<small>{sub}</small></button>
            {baixa}
        </div>
    }
}

#[component]
fn Aulas(id: String) -> impl IntoView {
    let a = app();
    a.pedir_extra(&id, SecaoTurma::Noticias);
    a.pedir_extra(&id, SecaoTurma::Tarefas);
    let i = id.clone();
    let extra =
        move |s: SecaoTurma| a.extras.with(|x| x.get(&(i.clone(), s)).and_then(|r| r.clone().ok())).unwrap_or_default();
    let (e1, e2) = (extra.clone(), extra);
    let i = id.clone();
    let avisos = move || {
        let t = a.turma(&i)?;
        let aviso = t.aviso.clone().map(|x| mural(cor(&t), format!("Aviso, {}", x.data), x.texto, String::new()));
        let not = e1(SecaoTurma::Noticias).noticias.unwrap_or_default();
        Some(view! {
            {aviso}
            {(!not.is_empty()).then(|| view! { <h2>"Notícias"</h2>{not.into_iter().map(|n| mural(cor(&t), n.data, n.titulo, String::new())).collect_view()} })}
        })
    };
    let i = id.clone();
    let entregas = move || {
        let l: Vec<Tarefa> = a.guardado.with(|g| {
            g.as_ref()
                .map(|g| g.dados.tarefas.iter().filter(|t| t.turma_id == i).cloned().collect())
                .unwrap_or_default()
        });
        let tt = e2(SecaoTurma::Tarefas).tarefas.unwrap_or_default();
        view! {
            {(!l.is_empty()).then(|| view! { <h2>"Entregas"</h2>{l.into_iter().map(|t| view! { <Prazo tarefa=t/> }).collect_view()} })}
            {(!tt.is_empty()).then(|| view! { <h2>"Tarefas da turma"</h2>{tt.into_iter().map(|t| {
                let vale = if t.nota { "vale nota" } else { "não vale nota" };
                view! { <div class="nota"><div>{t.titulo}<span>{format!("{}, {vale}, {}", t.periodo, plural(t.envios as i64, "envio", "envios"))}</span></div></div> }
            }).collect_view()} })}
        }
    };
    let publicadas = move || {
        let t = a.turma(&id)?;
        let Some(d) = a.detalhe(&id) else { return Some(espera(a, &id)) };
        let nov = d.novidades;
        let tps = d.topicos.unwrap_or_default();
        let vazio = tps.is_empty().then(|| view! { <Vazio texto="O professor ainda não publicou aulas."/> });
        let lista = tps
            .into_iter()
            .rev()
            .map(|p| {
                let quando =
                    if p.inicio == p.fim || p.fim.is_empty() { p.inicio } else { format!("{} a {}", p.inicio, p.fim) };
                view! {
                    <article class="mural" style=cor_css(&t)>
                        <span>{quando}</span><b>{p.titulo}</b>
                        {p.descricao.map(|x| view! { <p class="pre">{x}</p> })}
                        {p.itens.into_iter().map(|it| material(a, &t.id, it)).collect_view()}
                    </article>
                }
            })
            .collect_view();
        Some(view! {
            {(!nov.is_empty()).then(|| view! { <h2>"Novidades"</h2>{nov.into_iter().map(|n| view! { <div class="nota"><div>{n.texto}<span>{n.data}</span></div></div> }).collect_view()} })}
            <h2>"Aulas publicadas"</h2>{vazio}{lista}
        }.into_any())
    };
    view! { {avisos}{entregas}{publicadas} }
}

/// Seção buscada na hora: progresso, erro com nova tentativa, ou o conteúdo.
fn na_hora(
    a: App,
    id: String,
    s: SecaoTurma,
    mostrar: impl Fn(TurmaExtras) -> Option<AnyView> + Send + 'static,
) -> impl IntoView {
    a.pedir_extra(&id, s);
    move || {
        let i = id.clone();
        let de_novo = move || {
            let i = i.clone();
            view! { <button class="cta2 sec" on:click=move |_| a.pedir_extra(&i, s)>"Tentar de novo"</button> }
        };
        match a.extras.with(|x| x.get(&(id.clone(), s)).cloned()) {
            None => view! { <Buscando texto="Buscando no SIGAA…"/> }.into_any(),
            Some(Err(m)) => view! { <Vazio texto=m/>{de_novo()} }.into_any(),
            Some(Ok(x)) => mostrar(x).unwrap_or_else(|| {
                let t = if a.demo.get_untracked() {
                    format!(
                        "Na demonstração, veja em {}.",
                        a.turma(demo::TURMA_COM_EXTRAS).map(|t| t.nome).unwrap_or_default()
                    )
                } else {
                    "O professor ainda não publicou esta parte.".into()
                };
                view! { <Vazio texto=t/> }.into_any()
            }),
        }
    }
}

#[component]
fn Plano(id: String) -> impl IntoView {
    let a = app();
    let qual = RwSignal::new(None::<SecaoTurma>);
    const PARTES: [(SecaoTurma, &str); 3] = [
        (SecaoTurma::Plano, "Plano de ensino"),
        (SecaoTurma::Programa, "Programa da disciplina"),
        (SecaoTurma::Avaliacoes, "Datas de avaliação"),
    ];
    let chips = PARTES.map(|(s, n)| view! {
        <button class="chip" class:on=move || qual.get() == Some(s) on:click=move |_| qual.update(|q| *q = (*q != Some(s)).then_some(s))>{n}</button>
    });
    let corpo = move || {
        let c = a.turma(&id).map_or("#b9e5a5", |t| cor(&t));
        let bloco = move |t: &str, x: Option<String>| {
            x.filter(|x| !x.trim().is_empty()).map(|x| view! {
            <article class="mural" style=format!("--c:{c}")><span>{t.to_string()}</span><p class="pre">{x}</p></article>
        })
        };
        let datas = |l: Vec<DataAvaliacao>| {
            l.into_iter()
                .map(|x| {
                    [x.data, x.hora, x.descricao].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ")
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        match qual.get() {
            None => view! { <Vazio texto="Escolha o que ver. Cada um é buscado no SIGAA na hora."/> }.into_any(),
            Some(SecaoTurma::Plano) => na_hora(a, id.clone(), SecaoTurma::Plano, move |x| {
                let p = x.plano.filter(|p| *p != PlanoEnsino::default())?;
                let refs = |l: Vec<Referencia>| l.into_iter().map(|r| r.descricao).collect::<Vec<_>>().join("\n\n");
                let cron = p.cronograma.iter().map(|x| format!("{}  {}", x.inicio.get(..5).unwrap_or(&x.inicio), x.descricao)).collect::<Vec<_>>().join("\n");
                Some(view! {
                    {bloco("Metodologia", p.metodologia)}{bloco("Como será avaliado", p.avaliacao)}{bloco("Atendimento ao aluno", p.atendimento)}
                    {bloco("Datas de avaliação", Some(datas(p.avaliacoes)))}{bloco("Cronograma de aulas", Some(cron))}
                    {bloco("Referências básicas", Some(refs(p.basicas)))}{bloco("Referências complementares", Some(refs(p.complementares)))}
                }.into_any())
            }).into_any(),
            Some(SecaoTurma::Programa) => na_hora(a, id.clone(), SecaoTurma::Programa, move |x| {
                let p = x.programa.filter(|p| *p != Programa::default())?;
                let resumo = [p.carga_horaria, p.modalidade, p.periodo.map(|x| format!("Período {x}"))].into_iter().flatten().collect::<Vec<_>>().join(", ");
                Some(view! {
                    {bloco(p.componente.as_deref().unwrap_or("Componente"), Some(resumo))}
                    {bloco("Ementa", p.ementa)}{bloco("Objetivos", p.objetivos)}{bloco("Conteúdo", p.conteudo)}
                }.into_any())
            }).into_any(),
            Some(_) => na_hora(a, id.clone(), SecaoTurma::Avaliacoes, move |x| {
                let l = x.avaliacoes.filter(|l| !l.is_empty())?;
                Some(l.into_iter().map(|x| nota(x.descricao, x.hora, x.data.get(..5).unwrap_or(&x.data).to_string())).collect_view().into_any())
            }).into_any(),
        }
    };
    view! { <div class="chips" style="margin-top:18px">{chips}</div><div style="margin-top:16px">{corpo}</div> }
}

#[component]
fn Gente(id: String) -> impl IntoView {
    let a = app();
    let pessoa = |nome: String, sub: Vec<Option<String>>, foto: Option<FotoRef>| {
        let sub = sub.into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        let n = nome_proprio(&nome);
        view! { <div class="pessoa"><i class="sig" style="font-style:normal;--c:var(--folha)"><Foto foto=foto nome=n.clone()/></i><div><b>{n}</b><div class="sub peq" style="margin:0">{sub}</div></div></div> }
    };
    na_hora(a, id, SecaoTurma::Participantes, move |x| {
        let p = x.participantes.filter(|p| *p != Participantes::default())?;
        let n = p.discentes.len();
        Some(view! {
            <h2>{if p.docentes.len() == 1 { "Professor(a)" } else { "Professores" }}</h2>
            {p.docentes.into_iter().map(|d| pessoa(d.nome, vec![d.formacao.map(|f| frase(&f)), d.email], d.foto)).collect_view()}
            <h2>{format!("Colegas ({n})")}</h2>
            {p.discentes.into_iter().map(|d| pessoa(d.nome, vec![d.curso.map(|c| nome_proprio(&c)), d.email], d.foto)).collect_view()}
            <p class="sub peq" style="margin-top:12px">"Estes dados não ficam salvos no aparelho."</p>
        }.into_any())
    })
}
