//! Passagem de uma tela para outra. Usa as transições do próprio navegador; onde não existem, a troca é direta e fica
//! só a entrada em CSS.
use crate::rotas::Rota;
use js_sys::{Function, Promise, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use wasm_bindgen_futures::future_to_promise;

/// O que está à vista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vista {
    Capa,
    Preparo,
    App(Rota),
}

/// Nome do movimento, lido pelo CSS em `html[data-ida]`.
pub fn movimento(de: &Vista, para: &Vista) -> &'static str {
    let (Vista::App(de), Vista::App(para)) = (de, para) else { return "surge" };
    if matches!((de, para), (Rota::Materia(a, _), Rota::Materia(b, _)) if a == b) {
        return "surge";
    }
    match (nivel(de), nivel(para)) {
        (a, b) if a < b => "entra",
        (a, b) if a > b => "volta",
        _ => match aba(de).cmp(&aba(para)) {
            std::cmp::Ordering::Less => "direita",
            std::cmp::Ordering::Greater => "esquerda",
            std::cmp::Ordering::Equal => "surge",
        },
    }
}
/// Quantos toques a partir de uma aba.
fn nivel(r: &Rota) -> u8 {
    match r {
        Rota::Pessoais => 2,
        Rota::Materia(..) | Rota::Boletim | Rota::Avisos | Rota::Perfil => 1,
        _ => 0,
    }
}
/// Posição na barra de baixo.
pub fn aba(r: &Rota) -> usize {
    match r.aba() {
        Rota::Semana => 1,
        Rota::Materias => 2,
        Rota::Entregas => 3,
        _ => 0,
    }
}

/// Roda `mudar` entre a foto da tela antiga e a da nova.
pub fn animar(nome: &str, mudar: impl FnOnce() + 'static) {
    let doc = document();
    let iniciar = Reflect::get(&doc, &"startViewTransition".into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    let Some(iniciar) = iniciar else { return mudar() };
    if let Some(h) = doc.document_element() {
        let _ = h.set_attribute("data-ida", nome);
    }
    let troca = Closure::once_into_js(move || -> Promise {
        mudar();
        future_to_promise(async {
            leptos::task::tick().await; // a tela nova já está montada
            Ok(JsValue::UNDEFINED)
        })
    });
    if let Ok(t) = iniciar.call1(&doc, &troca) {
        // outra troca por cima cancela esta, e isso não é erro
        let nada = Closure::once_into_js(|_: JsValue| {});
        if let Some(p) = Reflect::get(&t, &"ready".into()).ok().and_then(|p| p.dyn_into::<Promise>().ok())
            && let Ok(pegar) = Reflect::get(&p, &"catch".into()).and_then(|f| f.dyn_into::<Function>())
        {
            let _ = pegar.call1(&p, &nada);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::rotas::Secao;
    #[test]
    fn direcao() {
        let m = |s| Rota::Materia("a".into(), s);
        for (de, para, nome) in [
            (Rota::Hoje, Rota::Materias, "direita"),
            (Rota::Entregas, Rota::Semana, "esquerda"),
            (Rota::Materias, m(Secao::Aulas), "entra"),
            (Rota::Hoje, m(Secao::Presenca), "entra"),
            (m(Secao::Aulas), m(Secao::Plano), "surge"),
            (Rota::Perfil, Rota::Pessoais, "entra"),
            (Rota::Pessoais, Rota::Perfil, "volta"),
            (m(Secao::Aulas), Rota::Hoje, "volta"),
        ] {
            assert_eq!(movimento(&Vista::App(de.clone()), &Vista::App(para.clone())), nome, "{de:?} {para:?}");
        }
        assert_eq!(movimento(&Vista::Capa, &Vista::App(Rota::Hoje)), "surge");
    }
}
