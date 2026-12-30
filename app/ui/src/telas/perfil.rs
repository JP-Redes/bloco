use crate::estado::{Folha, app};
use crate::pecas::*;
use crate::ponte;
use crate::rotas::Rota;
use crate::util::*;
use leptos::prelude::*;
use leptos::task::spawn_local;
use sigaa::agenda::*;
use sigaa::calculo::{br, numero};
use sigaa::contrato::Preferencias;
use std::collections::BTreeMap;

fn item(
    nome: impl Into<String>,
    sub: impl IntoView + 'static,
    dir: &'static str,
    f: impl Fn() + 'static,
) -> impl IntoView {
    view! { <button class="item" on:click=move |_| f()><b>{nome.into()}<small>{sub}</small></b><span>{dir}</span></button> }
}

#[component]
pub fn Perfil() -> impl IntoView {
    let a = app();
    let busca = RwSignal::new(String::new());
    let novidades = RwSignal::new(String::new());
    let emitindo = RwSignal::new(None::<&'static str>);

    let cabeca = move || {
        let al = a.guardado.with(|g| g.as_ref().map(|g| g.dados.aluno.clone()).unwrap_or_default());
        let nome = nome_proprio(&al.nome);
        let integ = numero(&al.integralizado);
        let linha = |v: Vec<String>| v.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        let com = |r: &str, v: &str| if v.is_empty() { String::new() } else { format!("{r} {v}") };
        let falta = if al.ch_pendente.is_empty() { String::new() } else { format!(", faltam {} h", al.ch_pendente) };
        let ind = |v: &str| numero(v).map_or("—".into(), |n| br(n, 2));
        view! {
            <div class="avatar"><Foto foto=al.foto.clone() nome=nome.clone()/></div>
            <h1>{nome}</h1>
            <p class="sub">{linha(vec![al.curso.clone(), al.campus.clone()])}</p>
            <p class="sub peq">{linha(vec![com("Matrícula", &al.matricula), al.status.to_lowercase(), com("entrada", &al.entrada)])}</p>
            <h2>"Seu curso"</h2>
            <div class="item">"Integralizado"<span>{integ.map_or("—".into(), |p| format!("{}%{falta}", br(p, 0)))}</span></div>
            <div class="passos curso" aria-hidden="true">{(0..10).map(|i| view! { <b class:f=(i as f64) < (integ.unwrap_or(0.0) / 10.0).round()></b> }).collect_view()}</div>
            <div class="item">"MC e IRA"<span>{format!("{} e {}", ind(&al.mc), ind(&al.ira))}</span></div>
        }
    };
    let doc = move |tipo: &'static str, nome: &'static str, sub: &'static str| {
        let texto = move || if emitindo.get() == Some(tipo) { "Emitindo…" } else { sub };
        item(nome, texto, "↓", move || {
            if a.demo.get_untracked() {
                return a.avisar("Na demonstração os documentos não são emitidos.");
            }
            if emitindo.get_untracked().is_some() {
                return;
            }
            emitindo.set(Some(tipo));
            spawn_local(async move {
                let r = ponte::documento(tipo).await;
                emitindo.set(None);
                if let Err(e) = r {
                    a.avisar(e.mensagem);
                }
            });
        })
    };
    let aviso = move |nome: &'static str,
                      sub: &'static str,
                      ler: fn(&Preferencias) -> bool,
                      mudar: fn(&mut Preferencias, bool)| {
        view! {
            <label class="item"><b>{nome}<small>{sub}</small></b>
                <input type="checkbox" prop:checked=move || a.preferencias.with(ler) on:change=move |e| {
                    let v = event_target_checked(&e);
                    if a.demo.get_untracked() {
                        a.avisar("Na demonstração os avisos não são enviados.");
                        a.preferencias.update(|p| mudar(p, v));
                        a.preferencias.update(|p| mudar(p, !v));
                        return;
                    }
                    a.mudar_preferencias(|p| mudar(p, v));
                }/>
            </label>
        }
    };
    let procurar = move || {
        busca.set("Procurando…".into());
        spawn_local(async move {
            match ponte::atualizacao(true).await {
                Ok(Some(v)) => {
                    busca.set(format!("Há uma versão nova: {}.", v.versao));
                    a.abrir_folha(Folha::Versao(v));
                }
                Ok(None) => busca.set("Você está na versão mais recente.".into()),
                Err(e) => busca.set(e.mensagem),
            }
        });
    };
    let ver_novidades = move || {
        spawn_local(async move {
            match ponte::novidades(false).await {
                Ok(n) if n.is_empty() => novidades.set("Esta versão não tem novidades anotadas.".into()),
                Ok(n) => a.abrir_folha(Folha::Novidades(n)),
                Err(e) => novidades.set(e.mensagem),
            }
        });
    };
    let testar = move || {
        a.demo.get().then(|| view! {
        <h2>"Testar situações"</h2><p class="sub peq">"Só existe na demonstração."</p>
        <label class="item">"SIGAA fora do ar"<input type="checkbox" prop:checked=move || a.demo_fora.get() on:change=move |e| { a.demo_fora.set(event_target_checked(&e)); a.demo_situacao(); }/></label>
        <label class="item">"Semestre encerrado"<input type="checkbox" prop:checked=move || a.demo_fim.get() on:change=move |e| { a.demo_fim.set(event_target_checked(&e)); a.demo_situacao(); }/></label>
        <button class="item" on:click=move |_| a.demo_preparo()><b>"Tela do primeiro acesso"</b><span>"›"</span></button>
    })
    };
    view! {
        <Voltar para=Rota::Hoje nome="Hoje"/>{cabeca}
        <Elo para=Rota::Pessoais class="item"><b>"Dados pessoais"<small>"Buscados no SIGAA na hora"</small></b><span>"›"</span></Elo>
        <h2>"Documentos"</h2>
        {doc("vinculo", "Declaração de vínculo", "PDF emitido pelo SIGAA")}
        {doc("frequencia", "Atestado de frequência", "PDF emitido pelo SIGAA")}
        {doc("comprovante", "Comprovante de matrícula", "PDF gerado no seu aparelho")}
        <h2>"Me avise sobre"</h2>
        {aviso("Entregas do dia", "De manhã, nos dias com prazo", |p| p.avisar_entregas, |p, v| p.avisar_entregas = v)}
        {aviso("Faltas perto do limite", "Precisa da senha salva", |p| p.avisar_faltas, |p, v| p.avisar_faltas = v)}
        {aviso("Mudança de sala", "Precisa da senha salva", |p| p.avisar_sala, |p, v| p.avisar_sala = v)}
        <p class="sub peq" style="margin-top:8px">"Faltas e sala são conferidas algumas vezes por dia com o app fechado. O Android pode atrasar."</p>
        <h2>"Aplicativo"</h2>
        <label class="item">"Tema escuro"<input type="checkbox" prop:checked=move || !a.preferencias.with(|p| p.tema_claro) on:change=move |e| {
            let v = !event_target_checked(&e);
            a.mudar_preferencias(|p| p.tema_claro = v);
        }/></label>
        {item("Hora das aulas", move || {
            if !a.pessoal.with(|p| p.horas.is_empty()) { "Definida por você" } else if a.horas().is_empty() { "O SIGAA não informou. Toque para definir" } else { "Informada pelo SIGAA" }
        }, "›", move || a.abrir_folha(Folha::Horas))}
        {item(format!("Versão {}", a.versao.get_untracked()), move || if busca.with(|b| b.is_empty()) { "Procurar atualização".into() } else { busca.get() }, "›", procurar)}
        {item("Novidades desta versão", move || novidades.get(), "›", ver_novidades)}
        {item("Feito por JP-Redes", || "Código aberto no GitHub", "›", move || {
            spawn_local(async move {
                if let Err(e) = ponte::abrir_link(env!("CARGO_PKG_REPOSITORY")).await {
                    a.avisar(e.mensagem);
                }
            });
        })}
        {item(if a.demo.get_untracked() { "Sair da demonstração" } else { "Sair da conta" }, "", "›", move || a.sair())}
        {testar}
    }
}

#[component]
pub fn Pessoais() -> impl IntoView {
    let a = app();
    a.pedir_pessoais();
    let corpo = move || {
        match a.pessoais.get() {
        None => view! { <Buscando texto="Buscando no SIGAA…"/> }.into_any(),
        Some(Err(m)) => view! { <Vazio texto=m/><button class="cta2 sec" on:click=move |_| a.pedir_pessoais()>"Tentar de novo"</button> }.into_any(),
        Some(Ok(p)) => p.secoes.into_iter().map(|s| view! {
            <h2>{s.titulo}</h2>{s.campos.into_iter().map(|c| view! { <div class="item">{c.rotulo}<span>{c.valor}</span></div> }).collect_view()}
        }).collect_view().into_any(),
    }
    };
    view! {
        <Voltar para=Rota::Perfil nome="Perfil"/><h1>"Dados pessoais"</h1>
        <p class="sub">"Como estão no SIGAA. CPF e outros documentos mostram só o final, e nada fica salvo no aparelho."</p>{corpo}
    }
}

/// Folha para definir a hora de cada aula.
#[component]
pub fn Horas() -> impl IntoView {
    let a = app();
    let ts = a
        .guardado
        .with_untracked(|g| g.as_ref().map(|g| g.dados.todas().cloned().collect::<Vec<_>>()).unwrap_or_default());
    let mut vagas: Vec<Vaga> = ts
        .iter()
        .flat_map(|t| &t.horarios)
        .flat_map(|h| h.aulas.iter().map(|x| Vaga { turno: h.turno, aula: *x }))
        .collect();
    vagas.sort();
    vagas.dedup();
    let atuais = untrack(|| a.horas());
    let valores: BTreeMap<Vaga, (String, String)> = vagas
        .iter()
        .map(|v| (*v, hora_da_vaga(&atuais, *v).map(|h| (h.inicio.clone(), h.fim.clone())).unwrap_or_default()))
        .collect();
    let valores = RwSignal::new(valores);
    let salvar = move |_| {
        let mut l = vec![];
        for (v, (i, f)) in valores.get_untracked() {
            if i.is_empty() && f.is_empty() {
                continue;
            }
            match (minutos(&i), minutos(&f)) {
                (Some(x), Some(y)) if x < y => l.push(HoraAula { turno: v.turno, aula: v.aula, inicio: i, fim: f }),
                _ => return a.avisar(format!("Confira a {}ª aula da {}.", v.aula, v.turno.nome())),
            }
        }
        a.mudar_pessoal(|p| p.horas = l);
        a.fechar_folha();
        a.avisar("Hora das aulas salva");
    };
    let linhas = vagas.iter().map(|v| {
        let v = *v;
        let (i, f) = valores.with_untracked(|x| x[&v].clone());
        let nome = format!("{}ª da {}", v.aula, v.turno.nome());
        view! {
            <div class="hora"><span>{nome.clone()}</span>
                <input class="campo" type="time" aria-label=format!("Início da {nome}") prop:value=i on:input=move |e| valores.update(|x| if let Some(h) = x.get_mut(&v) { h.0 = event_target_value(&e) })/>
                <input class="campo" type="time" aria-label=format!("Fim da {nome}") prop:value=f on:input=move |e| valores.update(|x| if let Some(h) = x.get_mut(&v) { h.1 = event_target_value(&e) })/>
            </div>
        }
    }).collect_view();
    let vazio = vagas.is_empty();
    view! {
        <h2 style="margin-top:0">"Hora das aulas"</h2>
        <p class="sub" style="margin-bottom:12px">"O SIGAA mostra códigos como 2N1234. Com a hora de cada aula, o app sabe qual está acontecendo agora."</p>
        {if vazio { view! { <Vazio texto="Você ainda não tem turmas com horário."/> }.into_any() } else { view! {
            {linhas}
            <button class="bt2 p" on:click=salvar>"Salvar"</button>
            {(!a.pessoal.with_untracked(|p| p.horas.is_empty())).then(|| view! { <button class="bt2" on:click=move |_| { a.mudar_pessoal(|p| p.horas.clear()); a.fechar_folha(); }>"Usar as do SIGAA"</button> })}
        }.into_any() }}
        <button class="bt2" on:click=move |_| a.fechar_folha()>"Fechar"</button>
    }
}
