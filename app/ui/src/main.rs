//! Interface do Bloco. Não acessa a rede: tudo passa pela `ponte`.
mod demo;
mod estado;
mod pecas;
mod ponte;
mod rotas;
mod telas;
mod transicao;
mod util;

use estado::{App, Folha, app};
use leptos::prelude::*;
use leptos::task::spawn_local;
use pecas::*;
use rotas::Rota;
use sigaa::contrato::{Aberto, EstadoSigaa};
use sigaa::tipos::TipoItem;
use std::collections::HashMap;
use std::time::Duration;
use telas::*;
use transicao::{Vista, aba, animar, movimento};
use wasm_bindgen::{JsCast, prelude::Closure};

fn main() {
    mount_to_body(Raiz);
}

#[component]
fn Raiz() -> impl IntoView {
    let a = App::novo();
    provide_context(a);
    a.iniciar();
    let _ = window_event_listener(leptos::ev::popstate, move |_| a.voltou());
    let voltar = Closure::<dyn Fn() -> bool>::new(move || a.voltar());
    let _ = js_sys::Reflect::set(&window(), &"blocoVoltar".into(), voltar.as_ref());
    voltar.forget(); // vive enquanto o app viver
    let _ = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            a.fechar_folha();
        }
    });
    let ao_voltar = Closure::<dyn Fn()>::new(move || {
        if document().visibility_state() == web_sys::VisibilityState::Visible {
            a.voltou_ao_app();
        }
    });
    let _ = document().add_event_listener_with_callback("visibilitychange", ao_voltar.as_ref().unchecked_ref());
    ao_voltar.forget(); // vive enquanto o app viver
    // relógio, e o SIGAA a cada minuto enquanto estiver fora (a cada 10 no resto)
    let minuto = StoredValue::new(0u32);
    let _ = set_interval_with_handle(
        move || {
            if a.demo.get_untracked() {
                return;
            }
            let agora = util::agora();
            if agora != a.agora.get_untracked() {
                a.agora.set(agora);
            }
            minuto.update_value(|m| *m += 1);
            let fora = a.situacao.with_untracked(|s| s.sigaa == EstadoSigaa::Fora || s.login_bloqueado());
            if minuto.get_value().is_multiple_of(if fora { 2 } else { 20 })
                && document().visibility_state() == web_sys::VisibilityState::Visible
            {
                a.ver_situacao();
            }
        },
        Duration::from_secs(30),
    );
    // a rota muda na hora; o que está à vista muda dentro da transição
    let destino = Memo::new(move |_| {
        if a.preparo.with(|p| p.is_some()) {
            return Vista::Preparo;
        }
        match a.rota.get() {
            Rota::Inicio => Vista::Capa,
            r => Vista::App(r),
        }
    });
    let vista = RwSignal::new(destino.get_untracked());
    let rolagem = StoredValue::new(HashMap::<String, i32>::new());
    Effect::new(move |_| {
        let para = destino.get();
        let de = vista.get_untracked();
        if de == para {
            return;
        }
        let nome = movimento(&de, &para);
        if let (Vista::App(r), Some(e)) = (&de, area_que_rola()) {
            rolagem.update_value(|m| {
                m.insert(r.texto(), e.scroll_top());
            });
        }
        animar(nome, move || {
            // trocas seguidas: vale sempre a última
            let para = destino.get_untracked();
            vista.set(para.clone());
            if let (Vista::App(r), "volta") = (para, nome) {
                let y = rolagem.with_value(|m| m.get(&r.texto()).copied().unwrap_or(0));
                spawn_local(async move {
                    leptos::task::tick().await;
                    if let Some(e) = area_que_rola() {
                        e.set_scroll_top(y);
                    }
                });
            }
        });
    });
    // 0: capa, 1: preparo, 2: app. A barra de baixo não é refeita ao trocar de tela
    let parte = Memo::new(move |_| match vista.get() {
        Vista::Capa => 0,
        Vista::Preparo => 1,
        Vista::App(_) => 2,
    });
    let tela = move || match parte.get() {
        0 => view! { <section class="tela on"><Inicio/></section> }.into_any(),
        1 => view! { <section class="tela on"><Preparo/></section> }.into_any(),
        _ => view! {
            <section class="tela on">
                {move || match vista.get() {
                    Vista::App(r) => view! { <Rolo rota=r/> }.into_any(),
                    _ => ().into_any(),
                }}
                <Abas/>
            </section>
        }
        .into_any(),
    };
    // a folha fechada fica mais um instante, para descer
    let (folha, descendo) = (RwSignal::new(None::<Folha>), RwSignal::new(false));
    Effect::new(move |_| match a.folha.get() {
        Some(f) => {
            descendo.set(false);
            folha.set(Some(f));
        }
        None if folha.with_untracked(|f| f.is_some()) => {
            descendo.set(true);
            set_timeout(
                move || {
                    if descendo.get_untracked() {
                        folha.set(None);
                        descendo.set(false);
                    }
                },
                Duration::from_millis(180),
            );
        }
        None => {}
    });
    view! {
        <div class="fone" class:claro=move || a.preferencias.with(|p| p.tema_claro)>
            {tela}
            {move || folha.get().map(|f| view! { <Fundo folha=f descendo=descendo/> })}
            {move || (!a.toast.with(|t| t.is_empty())).then(|| view! { <div class="toast" role="status">{a.toast.get()}</div> })}
        </div>
    }
}
fn area_que_rola() -> Option<web_sys::Element> {
    document().query_selector(".rolo").ok().flatten()
}

/// A área que rola, com puxar para atualizar.
#[component]
fn Rolo(rota: Rota) -> impl IntoView {
    let a = app();
    let el = NodeRef::<leptos::html::Main>::new();
    let inicio = StoredValue::new(None::<f64>);
    let puxado = RwSignal::new(0.0f64);
    let y = |e: &leptos::ev::TouchEvent| e.touches().get(0).map(|t| t.client_y() as f64);
    let corpo = match rota {
        Rota::Semana => view! { <Semana/> }.into_any(),
        Rota::Materias => view! { <Materias/> }.into_any(),
        Rota::Materia(id, s) => view! { <Materia id=id secao=s/> }.into_any(),
        Rota::Boletim => view! { <Boletim/> }.into_any(),
        Rota::Entregas => view! { <Entregas/> }.into_any(),
        Rota::Avisos => view! { <Avisos/> }.into_any(),
        Rota::Perfil => view! { <Perfil/> }.into_any(),
        Rota::Pessoais => view! { <Pessoais/> }.into_any(),
        _ => view! { <Hoje/> }.into_any(),
    };
    const LIMITE: f64 = 90.0;
    view! {
        <main class="rolo" node_ref=el
            on:touchstart=move |e| inicio.set_value(el.get_untracked().filter(|m| m.scroll_top() <= 0).and_then(|_| y(&e)))
            on:touchmove=move |e| if let (Some(i), Some(n)) = (inicio.get_value(), y(&e)) {
                let d = (n - i).max(0.0);
                if d > 24.0 || puxado.get_untracked() > 0.0 { puxado.set(d); }
            }
            on:touchend=move |_| {
                if puxado.get_untracked() > LIMITE { a.atualizar(true); }
                puxado.set(0.0);
                inicio.set_value(None);
            }
            on:touchcancel=move |_| { puxado.set(0.0); inicio.set_value(None); }>
            {move || (puxado.get() > 24.0).then(|| view! { <p class="sub peq" style="text-align:center;margin:0 0 12px">{move || if puxado.get() > LIMITE { "Solte para atualizar" } else { "Puxe para atualizar" }}</p> })}
            {corpo}
        </main>
    }
}

#[component]
fn Abas() -> impl IntoView {
    let a = app();
    const ABAS: [(Rota, &str, &str); 4] = [
        (Rota::Hoje, "Hoje", HOJE),
        (Rota::Semana, "Semana", SEMANA),
        (Rota::Materias, "Matérias", MATERIAS),
        (Rota::Entregas, "Entregas", ENTREGAS),
    ];
    let atual = Memo::new(move |_| aba(&a.rota.get()));
    view! {
        <nav aria-label="Principal" style=move || format!("--aba:{}", atual.get())>
            <s aria-hidden="true"></s>
            {ABAS.into_iter().enumerate().map(|(p, (r, n, i))| {
                view! {
                    <a href=format!("#{}", r.texto()) class:on=move || atual.get() == p
                        aria-current=move || (atual.get() == p).then_some("page")
                        on:click=move |e| { e.prevent_default(); a.ir(r.clone()); }><i><Icone d=i/></i>{n}</a>
                }
            }).collect_view()}
        </nav>
    }
}

#[component]
fn Fundo(folha: Folha, descendo: RwSignal<bool>) -> impl IntoView {
    let a = app();
    let fechar = move |_| a.fechar_folha();
    let corpo = match folha {
        Folha::Login => view! { <Login/> }.into_any(),
        Folha::Horas => view! { <Horas/> }.into_any(),
        Folha::Semestre => (move || match a.semestres.get() {
            None => view! { <h2 style="margin-top:0">"Semestre"</h2><Buscando texto="Buscando no SIGAA…"/> }.into_any(),
            Some(s) => {
                let visto = a.semestre_visto();
                view! {
                    <h2 style="margin-top:0">"Semestre"</h2>
                    {s.semestres.into_iter().map(|x| {
                        let n = x.turmas.len() as i64;
                        let sub = util::plural(n, "turma", "turmas") + if x.semestre == s.atual { ", semestre atual" } else { "" };
                        let (este, id) = (x.semestre == visto, x.semestre.clone());
                        view! { <button class="caixa" on:click=move |_| { a.semestre.set(id.clone()); a.fechar_folha(); }><span class="g"><b>{x.semestre}</b><span class="mut">{sub}</span></span>{este.then_some("✓")}</button> }
                    }).collect_view()}
                }.into_any()
            }
        }).into_any(),
        Folha::Versao(v) => {
            let (url, versao) = (v.url.clone(), v.versao.clone());
            view! {
                <h2 style="margin-top:0">"Nova versão disponível"</h2>
                <p>{format!("A versão {} já pode ser baixada. Você está usando a {}.", v.versao, a.versao.get_untracked())}</p>
                {v.notas.into_iter().map(|n| view! { <div class="caixa">{n}</div> }).collect_view()}
                <button class="bt2 p" on:click=move |_| {
                    let u = url.clone();
                    a.fechar_folha();
                    spawn_local(async move { if let Err(e) = ponte::abrir_link(&u).await { a.avisar(e.mensagem); } });
                }>"Baixar atualização"</button>
                <button class="bt2" on:click=move |_| {
                    let v = versao.clone();
                    a.fechar_folha();
                    spawn_local(async move { let _ = ponte::adiar(&v).await; });
                }>"Agora não"</button>
            }.into_any()
        }
        Folha::Novidades(n) => {
            on_cleanup(|| spawn_local(async { let _ = ponte::novidades_vistas().await; }));
            view! {
                <h2 style="margin-top:0">{format!("Novidades da versão {}", a.versao.get_untracked())}</h2>
                {n.into_iter().map(|n| view! { <div class="caixa">{n}</div> }).collect_view()}
                <button class="bt2 p" on:click=fechar>"Entendi"</button>
            }.into_any()
        }
        Folha::Apagar(m) => view! {
            <h2 style="margin-top:0">"Apagar marcação?"</h2><p>{m.titulo}</p>
            <button class="bt2 p" on:click=move |_| {
                let id = m.id.clone();
                a.mudar_pessoal(|p| p.marcacoes.retain(|x| x.id != id));
                a.fechar_folha();
            }>"Apagar"</button>
            <button class="bt2" on:click=fechar>"Cancelar"</button>
        }.into_any(),
        Folha::Visor { titulo, aberto } => {
            let (caminho, meio) = match aberto {
                Aberto::Imagem { caminho } => { let s = ponte::endereco(&caminho); (caminho, view! { <img class="visor" src=s alt=titulo.clone()/> }.into_any()) }
                Aberto::Video { caminho } => { let s = ponte::endereco(&caminho); (caminho, view! { <video class="visor" src=s controls playsinline></video> }.into_any()) }
                Aberto::Fora => (String::new(), ().into_any()),
            };
            view! {
                <b style="overflow-wrap:anywhere">{titulo}</b>{meio}
                <button class="bt2 p" on:click=move |_| {
                    let c = caminho.clone();
                    spawn_local(async move { if let Err(e) = ponte::compartilhar(&c).await { a.avisar(e.mensagem); } });
                }>"Salvar ou compartilhar"</button>
                <button class="bt2" on:click=fechar>"Fechar"</button>
            }.into_any()
        }
        Folha::Exemplo(i) => {
            let meio = match i.tipo {
                TipoItem::Video => view! { <div class="video" aria-label="Vídeo de exemplo">"▶"</div> }.into_any(),
                TipoItem::Arquivo => view! { <div class="pg"><b>"Página 1"</b><i></i><i></i><i style="width:60%"></i><i></i><i></i><i style="width:75%"></i></div> }.into_any(),
                _ => ().into_any(),
            };
            view! {
                <b style="overflow-wrap:anywhere">{i.titulo}</b>{meio}
                <p class="sub">"Exemplo da demonstração. Com a sua conta, o material abre de verdade."</p>
                <button class="bt2 p" on:click=fechar>"Fechar"</button>
            }.into_any()
        }
    };
    view! {
        <div class="fundo" class:descendo=move || descendo.get() on:click=move |e| if e.target() == e.current_target() { a.fechar_folha() }>
            <div class="folha" role="dialog" aria-modal="true">{corpo}</div>
        </div>
    }
}
