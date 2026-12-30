use crate::estado::{Folha, app};
use crate::pecas::Fora;
use crate::ponte;
use leptos::prelude::*;
use leptos::task::spawn_local;
use sigaa::contrato::EstadoSigaa;

#[component]
pub fn Inicio() -> impl IntoView {
    let a = app();
    const BLOCOS: [&str; 24] =
        ["a", "", "b", "a", "", "a", "", "a", "a", "", "b", "", "b", "", "c", "a", "", "a", "a", "b", "", "a", "a", ""];
    view! {
        <div class="capa">
            <div class="painel" aria-hidden="true">
                {BLOCOS.into_iter().enumerate().map(|(i, c)| {
                    view! { <i class=c style=format!("animation-delay:{}ms", (i % 6 + i / 6) * 60)></i> }
                }).collect_view()}
            </div>
            <h1>"Bloco"</h1>
            <p>"Seu semestre no IFC, aula por aula."</p>
            <p style="font-size:13px">"Projeto de estudante, não oficial. Sua senha vai só para o SIGAA."</p>
            <Fora/>
            <div class="acoes">
                <button class="cta" on:click=move |_| a.abrir_folha(Folha::Login)>"Entrar"</button>
                <button class="cta2 sec" on:click=move |_| a.entrar_demo()>"Ver demonstração"</button>
            </div>
        </div>
    }
}

#[component]
pub fn Login() -> impl IntoView {
    let a = app();
    let usuario = NodeRef::<leptos::html::Input>::new();
    let senha = NodeRef::<leptos::html::Input>::new();
    let (ver, salvar) = (RwSignal::new(false), RwSignal::new(a.salva.with_untracked(|s| s.is_some())));
    let indo = RwSignal::new(false);
    let erro = RwSignal::new(String::new());

    let terminar = move |r: sigaa::erro::Resultado<()>| {
        indo.set(false);
        match r {
            Ok(()) => a.entrou(),
            Err(e) => {
                erro.set(e.mensagem);
                a.ver_situacao();
            }
        }
    };
    let entrar = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        let campo = |n: NodeRef<leptos::html::Input>| n.get_untracked().map(|i| i.value()).unwrap_or_default();
        let (u, s) = (campo(usuario), campo(senha));
        if indo.get_untracked() {
            return;
        }
        if u.trim().is_empty() || s.is_empty() {
            return erro.set("Preencha o usuário e a senha.".into());
        }
        erro.set(String::new());
        indo.set(true);
        spawn_local(async move { terminar(ponte::entrar(&u, &s, salvar.get_untracked()).await) });
    };
    let com_salva = move |_| {
        if !indo.get_untracked() {
            erro.set(String::new());
            indo.set(true);
            spawn_local(async move {
                let r = ponte::entrar_salva().await;
                if r.as_ref().is_err_and(|e| e.tipo == sigaa::erro::TipoErro::Credenciais) {
                    a.salva.set(None); // o SIGAA recusou: a senha salva foi apagada
                }
                terminar(r);
            });
        }
    };
    let esquecer = move |_| {
        spawn_local(async move {
            match ponte::esquecer_senha().await {
                Ok(()) => a.salva.set(None),
                Err(e) => erro.set(e.mensagem),
            }
        })
    };
    let travado = move || a.situacao.with(|s| s.login_bloqueado());

    view! {
        <h2 style="margin-top:0">"Entrar"</h2>
        <Fora/>
        <Show when=move || !travado() fallback=move || view! {
            <button class="cta2" on:click=move |_| a.ver_situacao()>"Verificar de novo"</button>
        }>
            {move || a.situacao.with(|s| s.sigaa == EstadoSigaa::SemInternet).then(|| view! {
                <button class="cta2 sec" on:click=move |_| a.ver_situacao()>"Verificar de novo"</button>
            })}
            {move || a.salva.get().map(|u| view! {
                <button class="cta2" disabled=move || indo.get() on:click=com_salva>"Entrar como "{u}</button>
                <button class="cta2 sec" disabled=move || indo.get() on:click=esquecer>"Apagar a senha salva"</button>
                <p class="sub" style="margin:18px 0 6px">"Ou entre com outra conta:"</p>
            })}
            <form on:submit=entrar>
                <p class="sub" style="margin-bottom:12px">"Use o mesmo usuário e senha do SIGAA."</p>
                <label class="sub peq">"Usuário"
                    <input class="campo" node_ref=usuario autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="60"/>
                </label>
                <label class="sub peq" style="display:block;margin-top:12px">"Senha"
                    <span class="senha">
                        <input class="campo" node_ref=senha type=move || if ver.get() { "text" } else { "password" }
                            autocomplete="current-password" autocapitalize="none" spellcheck="false" maxlength="200"/>
                        <button type="button" class="chip" on:click=move |_| ver.update(|v| *v = !*v)>
                            {move || if ver.get() { "Ocultar" } else { "Mostrar" }}
                        </button>
                    </span>
                </label>
                <label class="item">"Salvar senha neste celular"
                    <input type="checkbox" prop:checked=move || salvar.get() on:change=move |e| salvar.set(event_target_checked(&e))/>
                </label>
                <p class="sub peq">"Salva cifrada no aparelho. Sem ela, o app pede a senha quando a sessão do SIGAA terminar."</p>
                {move || (!erro.with(|e| e.is_empty())).then(|| view! { <p class="perigo" role="alert" style="margin-top:12px"><b>{erro.get()}</b></p> })}
                <button class="cta2" disabled=move || indo.get()>{move || if indo.get() { "Entrando…" } else { "Entrar" }}</button>
            </form>
        </Show>
    }
}
