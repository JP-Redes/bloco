use crate::estado::app;
use crate::pecas::*;
use crate::rotas::Rota;
use crate::util::*;
use leptos::prelude::*;
use sigaa::calculo::*;
use sigaa::tipos::*;

#[component]
pub fn Materias() -> impl IntoView {
    let a = app();
    let cartao = move |t: Turma| {
        let d = a.detalhe(&t.id);
        let m = media_da_turma(&t, d.as_ref());
        let rotulo = if t.encerrada {
            "encerrada"
        } else if m.is_some() {
            "média parcial"
        } else {
            "sem nota ainda"
        };
        let f = faltas(&t, d.as_ref());
        let folga = d.as_ref().and_then(|d| limite_faltas(d).zip(f)).map(|(lim, f)| {
            let texto = match lim as i64 - f as i64 {
                _ if t.encerrada => plural(f as i64, "falta", "faltas"),
                r if r < 0 => "passou do limite de faltas".into(),
                1 => "resta 1 falta".into(),
                r => format!("restam {r} faltas"),
            };
            // um número absurdo vindo do SIGAA não pode virar milhões de quadradinhos
            let barra = (lim <= 100).then(|| view! {
                <div class="mini" aria-hidden="true">{(0..lim).map(|i| view! { <i class:x=i < f></i> }).collect_view()}</div>
            });
            view! {
                {barra}
                <small>{texto}</small>
            }
        });
        view! {
            <Elo para=da_materia(&t.id) class="mat" style=cor_css(&t)>
                <Sig turma=t.clone()/><b>{t.nome.clone()}</b>
                <div class="n">{m.map_or("—".into(), |m| br(m, 1))}</div><small>{rotulo}</small>{folga}
            </Elo>
        }
    };
    let corpo = move || {
        let ts = turmas_vistas(&a);
        let (visto, momento) = (a.semestre_visto(), a.semestre_do_momento());
        let n = ts.len();
        let (enc, and): (Vec<_>, Vec<_>) = ts.into_iter().partition(|t| t.encerrada);
        let outro = (visto != momento).then(|| view! {
            <div class="aviso-falta"><p>"Semestre anterior, só para consulta. "<button class="chip on" on:click=move |_| a.semestre.set(String::new())>{format!("Voltar para {momento}")}</button></p></div>
        });
        let vazio = (n == 0).then(|| view! { <Vazio texto="Nenhuma turma neste semestre."/> });
        let so_enc = and.is_empty();
        view! {
            <p class="sub">{format!("{} em {visto}.", plural(n as i64, "disciplina", "disciplinas"))}</p>
            {outro}{vazio}
            {(!and.is_empty()).then(|| view! { <div class="mats">{and.into_iter().map(cartao).collect_view()}</div> })}
            {(!enc.is_empty()).then(|| view! {
                {(!so_enc).then(|| view! { <h2>"Encerradas"</h2> })}
                <div class="mats" style=if so_enc { "" } else { "margin-top:0" }>{enc.into_iter().map(cartao).collect_view()}</div>
            })}
        }
    };
    view! {
        <div class="topo"><h1>"Matérias"</h1><BotaoSemestre/></div>
        {corpo}
        <Elo para=Rota::Boletim class="cta2">"Abrir boletim"</Elo>
    }
}

#[component]
pub fn Boletim() -> impl IntoView {
    let a = app();
    move || {
        let g = a.guardado.get().unwrap_or_default();
        let al = &g.dados.aluno;
        let indice = |v: &str| numero(v).map_or("—".into(), |n| br(n, 2));
        let momento = a.semestre_do_momento();
        let linhas = g.dados.todas().cloned().map(|t| {
            let d = g.detalhes.iter().find(|d| d.turma_id == t.id);
            let av = d.and_then(|d| d.avaliacoes.clone()).unwrap_or_default();
            let n = t.notas.clone().unwrap_or_default();
            let f = faltas(&t, d).map_or("faltas não lançadas".into(), |f| plural(f as i64, "falta", "faltas"));
            let p = d.and_then(presenca).map_or("sem frequência".into(), |p| format!("{}% de presença", br(p, 0)));
            let fim = if n.situacao.is_empty() { String::new() } else { format!(", {}", n.situacao.to_lowercase()) };
            view! {
                <Elo para=da_materia(&t.id)><Sig turma=t.clone()/>
                    <div style="flex:1"><b>{t.nome.clone()}</b><div class="sub peq">
                        {format!("AV1 {}, AV2 {}, AV3 {}", ou_traco(&av.av1), ou_traco(&av.av2), ou_traco(&av.av3))}<br/>
                        {format!("Unid. 1 {}, Unid. 2 {}{}", ou_traco(&n.u1), ou_traco(&n.u2), if n.rec.is_empty() { String::new() } else { format!(", Rec. {}", n.rec) })}<br/>
                        {format!("{f}, {p}{fim}")}
                    </div></div><em class="res">{n.resultado}</em></Elo>
            }
        }).collect_view();
        let antigos = g.dados.historico.iter().filter(|p| p.semestre != momento && p.semestre != al.semestre).map(|p| view! {
            <h2>{p.semestre.clone()}</h2>
            {p.disciplinas.iter().map(|x| {
                let n = &x.notas;
                let sub = [x.codigo.clone(), numero(&n.faltas).map(|f| plural(f as i64, "falta", "faltas")).unwrap_or_default(), n.situacao.to_lowercase()];
                nota(x.nome.clone(), sub.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "), n.resultado.clone())
            }).collect_view()}
        }).collect_view();
        view! {
            <Voltar para=Rota::Materias nome="Matérias"/>
            <h1>"Boletim"</h1><p class="sub">{format!("MC {}, IRA {}", indice(&al.mc), indice(&al.ira))}</p>
            <h2>{momento.clone()}</h2><div class="legenda">{linhas}</div>{antigos}
        }
    }
}
