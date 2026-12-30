//! Peças usadas por várias telas.
use crate::estado::{App, Folha, app};
use crate::rotas::{Rota, Secao};
use crate::util::*;
use leptos::prelude::*;
use sigaa::agenda::*;
use sigaa::contrato::*;
use sigaa::tipos::*;

pub const SETA: &str = r#"<path d="m14 6-6 6 6 6"/>"#;
pub const SETA_DIREITA: &str = r#"<path d="m10 6 6 6-6 6"/>"#;
pub const HOJE: &str = r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M19 5l-1.5 1.5M6.5 17.5 5 19"/>"#;
pub const SEMANA: &str = r#"<rect x="3" y="3" width="7" height="11" rx="1"/><rect x="14" y="3" width="7" height="6" rx="1"/><rect x="3" y="18" width="7" height="3" rx="1"/><rect x="14" y="13" width="7" height="8" rx="1"/>"#;
pub const MATERIAS: &str =
    r#"<path d="M4 4h6a2 2 0 0 1 2 2v14a2 2 0 0 0-2-2H4zM20 4h-6a2 2 0 0 0-2 2v14a2 2 0 0 1 2-2h6z"/>"#;
pub const ENTREGAS: &str = r#"<rect x="3" y="3" width="18" height="18" rx="4"/><path d="m8 12 3 3 5-6"/>"#;
pub const SINO: &str = r#"<path d="M6 9a6 6 0 0 1 12 0c0 6 2 7 2 8H4c0-1 2-2 2-8M10 21h4"/>"#;
pub const ATUALIZAR: &str = r#"<path d="M20 12a8 8 0 1 1-2.5-5.8M20 4v4h-4"/>"#;

/// Desenho fixo do app (nunca texto do SIGAA).
#[component]
pub fn Icone(d: &'static str) -> impl IntoView {
    view! { <svg viewBox="0 0 24 24" aria-hidden="true" inner_html=d></svg> }
}

/// Link para outra tela do app.
#[component]
pub fn Elo(
    para: Rota,
    #[prop(optional, into)] class: String,
    #[prop(optional, into)] style: String,
    #[prop(optional, into)] rotulo: Option<String>,
    children: Children,
) -> impl IntoView {
    let a = app();
    let href = format!("#{}", para.texto());
    view! {
        <a href=href class=class style=style aria-label=rotulo on:click=move |e| {
            e.prevent_default();
            a.ir(para.clone());
        }>{children()}</a>
    }
}
pub fn da_materia(id: &str) -> Rota {
    Rota::Materia(id.into(), Secao::Presenca)
}

#[component]
pub fn Voltar(para: Rota, nome: &'static str) -> impl IntoView {
    view! { <Elo para=para class="volta"><Icone d=SETA/>{nome}</Elo> }
}
#[component]
pub fn Sig(turma: Turma) -> impl IntoView {
    view! { <i class="sig" style=format!("font-style:normal;{}", cor_css(&turma))>{sigla(&turma.nome)}</i> }
}
#[component]
pub fn Buscando(texto: &'static str) -> impl IntoView {
    view! { <p class="busca" role="status"><span class="gira"></span>{texto}</p> }
}
#[component]
pub fn Vazio(#[prop(into)] texto: String) -> impl IntoView {
    view! { <p class="sub">{texto}</p> }
}

/// Cartão do mural. Todo texto entra como texto, nunca como HTML.
pub fn mural(cor: &str, sobre: String, titulo: String, texto: String) -> impl IntoView + use<> {
    view! {
        <article class="mural" style=format!("--c:{cor}")>
            <span>{sobre}</span>
            {(!titulo.is_empty()).then(|| view! { <b>{titulo}</b> })}
            {(!texto.is_empty()).then(|| view! { <p class="pre">{texto}</p> })}
        </article>
    }
}
/// Linha com rótulo, detalhe e valor.
pub fn nota(rotulo: impl Into<String>, detalhe: impl Into<String>, valor: impl Into<String>) -> AnyView {
    let detalhe = detalhe.into();
    view! {
        <div class="nota">
            <div>{rotulo.into()}{(!detalhe.is_empty()).then(|| view! { <span>{detalhe}</span> })}</div>
            <em>{ou_traco(&valor.into())}</em>
        </div>
    }
    .into_any()
}

/// SIGAA fora do ar e manutenções anunciadas.
#[component]
pub fn Fora() -> impl IntoView {
    let a = app();
    move || {
        let s = a.situacao.get();
        if a.demo.get() {
            return None; // dados fictícios não dependem do SIGAA
        }
        let ambar = "#f2b84b";
        let logado = a.guardado.with(|g| g.is_some());
        let mut v = vec![];
        if s.avisos.is_empty() && s.sigaa == EstadoSigaa::Fora {
            let desde = s.desde.map(|d| format!(", desde {}", quando(d))).unwrap_or_default();
            let t = if logado {
                "Você está vendo os últimos dados salvos no celular."
            } else {
                "O login volta quando o SIGAA estiver no ar."
            };
            v.push(
                mural(ambar, format!("SIGAA fora do ar{desde}"), "O SIGAA não está respondendo".into(), t.into())
                    .into_any(),
            );
        }
        if s.sigaa == EstadoSigaa::SemInternet {
            v.push(
                mural(
                    ambar,
                    "Sem internet".into(),
                    "Não deu para falar com o SIGAA".into(),
                    "Confira a conexão do celular.".into(),
                )
                .into_any(),
            );
        }
        for x in s.avisos {
            let sobre = if x.ativo { "Aviso de manutenção" } else { "Manutenção marcada" };
            let previsao = x.previsao.map(|p| format!("\nPrevisão de volta: {p}.")).unwrap_or_default();
            v.push(mural(ambar, sobre.into(), x.titulo, x.texto + &previsao).into_any());
        }
        (!v.is_empty()).then(|| view! { <div style="margin-top:18px">{v}</div> })
    }
}

#[component]
pub fn Foto(foto: Option<FotoRef>, nome: String) -> impl IntoView {
    let a = app();
    let letra = inicial(&nome);
    move || match foto.as_ref().and_then(|f| a.foto(f)) {
        Some(src) => view! { <img class="foto" src=src alt=""/> }.into_any(),
        None => letra.clone().into_any(),
    }
}

/// Prazo do SIGAA, com a marca de "feito" que vale só no aparelho.
#[component]
pub fn Prazo(tarefa: Tarefa) -> impl IntoView {
    let a = app();
    let id = tarefa.id.clone();
    let id2 = id.clone();
    let cor = a.turma(&tarefa.turma_id).map_or_else(|| "--c:#b9e5a5".into(), |t| cor_css(&t));
    let (d, m) = a.agora.get_untracked();
    let passou = vencido(&tarefa.prazo, d, m);
    let sub = format!("{}, {}, {}", tarefa.turma, prazo_curto(&tarefa.prazo), tarefa.tipo.to_lowercase());
    view! {
        <label class="tar" style=cor>
            <input type="checkbox" prop:checked=move || a.pessoal.with(|p| p.feitas.contains(&id)) on:change=move |_| {
                let id = id2.clone();
                a.mudar_pessoal(|p| if !p.feitas.remove(&id) { p.feitas.insert(id); });
            }/>
            <div style="flex:1"><b>{tarefa.nome}</b><span>{sub}{passou.then_some(", prazo encerrado")}</span></div>
        </label>
    }
}
#[component]
pub fn Marca(marcacao: Marcacao) -> impl IntoView {
    let a = app();
    let m = marcacao;
    let t = m.turma_id.as_deref().and_then(|i| a.turma(i));
    let cor = t.as_ref().map_or_else(|| "--c:#b9e5a5".into(), cor_css);
    let dia = de_iso(&m.data).map(dia_mes).unwrap_or_default();
    let sub = [Some(m.tipo.nome().to_string()), m.hora.clone(), t.map(|t| t.nome), Some(dia)];
    let sub = sub.into_iter().flatten().collect::<Vec<_>>().join(", ");
    let (id, apagar) = (m.id.clone(), m.clone());
    view! {
        <label class="tar" style=cor>
            <input type="checkbox" prop:checked=m.feito on:change=move |_| {
                a.mudar_pessoal(|p| p.marcacoes.iter_mut().filter(|x| x.id == id).for_each(|x| x.feito = !x.feito));
            }/>
            <div style="flex:1"><b>{m.titulo.clone()}</b><span>{sub}</span></div>
            <button class="apaga" aria-label=format!("Apagar {}", m.titulo) on:click=move |e| {
                e.prevent_default();
                a.abrir_folha(Folha::Apagar(apagar.clone()));
            }>"✕"</button>
        </label>
    }
}

/// Formulário de marcação para o dia escolhido.
#[component]
pub fn NovaMarcacao() -> impl IntoView {
    let a = app();
    let aberto = RwSignal::new(false);
    let titulo = NodeRef::<leptos::html::Input>::new();
    let data_ = NodeRef::<leptos::html::Input>::new();
    let hora = NodeRef::<leptos::html::Input>::new();
    let tipo = NodeRef::<leptos::html::Select>::new();
    let turma = NodeRef::<leptos::html::Select>::new();
    let salvar = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        let v = |n: NodeRef<leptos::html::Input>| n.get_untracked().map(|i| i.value()).unwrap_or_default();
        let s = |n: NodeRef<leptos::html::Select>| n.get_untracked().map(|i| i.value()).unwrap_or_default();
        let t = v(titulo).trim().to_string();
        if t.is_empty() {
            return a.avisar("Escreva um título.");
        }
        let Some(dia) = de_iso(&v(data_)) else { return a.avisar("Escolha uma data.") };
        if a.pessoal.with_untracked(|p| p.marcacoes.len() >= MAX_MARCACOES) {
            return a.avisar("Você chegou ao máximo de marcações. Apague alguma antiga.");
        }
        let (h, tt) = (v(hora), s(turma));
        let m = Marcacao {
            id: format!("m{}", js_sys::Date::now() as i64),
            titulo: t,
            data: iso(dia),
            hora: hora_valida(&h).then_some(h),
            tipo: TipoMarcacao::TODOS.into_iter().find(|x| x.nome() == s(tipo)).unwrap_or_default(),
            turma_id: (!tt.is_empty()).then_some(tt),
            feito: false,
        };
        a.mudar_pessoal(|p| {
            p.marcacoes.push(m);
            ordenar(&mut p.marcacoes);
        });
        aberto.set(false);
        a.avisar("Marcação salva");
    };
    move || {
        if !aberto.get() {
            return view! { <button class="cta2" on:click=move |_| aberto.set(true)>"Nova marcação"</button> }
                .into_any();
        }
        let turmas = a.guardado.with_untracked(|g| g.as_ref().map(|g| g.dados.turmas.clone()).unwrap_or_default());
        view! {
            <form class="sim" on:submit=salvar>
                <p><b>"Nova marcação"</b></p>
                <input class="campo" node_ref=titulo placeholder="Título (ex.: Estudar para a prova)" maxlength="120" aria-label="Título"/>
                <input class="campo" node_ref=data_ type="date" aria-label="Data" prop:value=iso(a.dia.get_untracked())/>
                <input class="campo" node_ref=hora type="time" aria-label="Hora (opcional)"/>
                <select class="campo" node_ref=tipo aria-label="Tipo">
                    {TipoMarcacao::TODOS.map(|t| view! { <option value=t.nome()>{t.nome()}</option> })}
                </select>
                <select class="campo" node_ref=turma aria-label="Matéria">
                    <option value="">"Sem matéria"</option>
                    {turmas.into_iter().map(|t| view! { <option value=t.id>{t.nome}</option> }).collect_view()}
                </select>
                <button class="cta2">"Salvar marcação"</button>
                <button type="button" class="cta2 sec" on:click=move |_| aberto.set(false)>"Cancelar"</button>
            </form>
        }
        .into_any()
    }
}

#[component]
pub fn BotaoSemestre() -> impl IntoView {
    let a = app();
    view! {
        <button class="bt chip-sem" aria-label="Escolher semestre" on:click=move |_| {
            a.abrir_folha(Folha::Semestre);
            a.pedir_semestres();
        }>{move || a.semestre_visto()}" ▾"</button>
    }
}

/// Turmas do semestre escolhido.
pub fn turmas_vistas(a: &App) -> Vec<Turma> {
    let s = a.semestre.get();
    if s.is_empty() || s == a.semestre_do_momento() {
        return a.guardado.with(|g| g.as_ref().map(|g| g.dados.todas().cloned().collect()).unwrap_or_default());
    }
    a.semestres.with(|x| {
        x.as_ref()
            .and_then(|x| x.semestres.iter().find(|x| x.semestre == s))
            .map(|x| x.turmas.clone())
            .unwrap_or_default()
    })
}
