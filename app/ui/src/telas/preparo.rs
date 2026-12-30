//! Primeira carga: enquanto não há nada salvo, esta tela fica no lugar do app até tudo chegar.
use crate::estado::app;
use crate::pecas::Fora;
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Passo {
    Materias,
    Foto,
    Turmas,
    Horas,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Andamento {
    pub passo: Passo,
    /// Matérias já abertas, e quantas são. Zero enquanto a lista não chega.
    pub abertas: usize,
    pub total: usize,
}
impl Andamento {
    pub const INICIO: Self = Self { passo: Passo::Materias, abertas: 0, total: 0 };

    /// Quantos dos `n` blocos acender. Cada matéria pesa como um passo, porque é uma página do SIGAA.
    fn blocos(&self, n: usize) -> usize {
        let feitos = match self.passo {
            Passo::Materias => return 0,
            Passo::Foto => 1,
            Passo::Turmas => 2 + self.abertas,
            Passo::Horas => 2 + self.total,
        };
        n * feitos / (3 + self.total)
    }
}

#[component]
pub fn Preparo() -> impl IntoView {
    let a = app();
    const BLOCOS: usize = 24;
    // a cada volta os blocos acendem fora de ordem: 7 não divide 24, então nenhum se repete
    let ordem = |i: usize| i * 7 % BLOCOS;
    let agora = move || a.preparo.get().unwrap_or(Andamento::INICIO);
    let acesos = Memo::new(move |_| agora().blocos(BLOCOS));
    let linha = move |p: Passo, nome: &'static str| {
        let estado = move || {
            let x = agora();
            match p.cmp(&x.passo) {
                std::cmp::Ordering::Less => "ok",
                std::cmp::Ordering::Equal => "indo",
                std::cmp::Ordering::Greater => "",
            }
        };
        let conta = move || {
            let x = agora();
            (p == Passo::Turmas && x.passo == p).then(|| format!("{} de {}", x.abertas, x.total))
        };
        view! {
            <li class=estado>
                <i aria-hidden="true">{move || match estado() {
                    "ok" => "✓".into_any(),
                    "indo" => view! { <span class="gira"></span> }.into_any(),
                    _ => ().into_any(),
                }}</i>
                <span>{nome}</span><em>{conta}</em>
            </li>
        }
    };
    view! {
        <div class="capa preparo">
            <div class="painel" aria-hidden="true">
                {(0..BLOCOS).map(|i| {
                    let cor = ["a", "a", "b"][i % 3];
                    view! { <i class=move || if ordem(i) < acesos.get() { cor } else { "" }></i> }
                }).collect_view()}
            </div>
            <h1>"Montando seu Bloco"</h1>
            <p>"Buscando tudo no SIGAA. É só neste primeiro acesso: depois o app abre com o que já está salvo."</p>
            <Fora/>
            <ul>
                {linha(Passo::Materias, "Matérias e notas")}
                {linha(Passo::Foto, "Sua foto")}
                {linha(Passo::Turmas, "Faltas, avisos e materiais")}
                {linha(Passo::Horas, "Horário das aulas")}
            </ul>
            <p class="so-leitor" role="status">{move || match agora().passo {
                Passo::Materias => "Buscando matérias e notas",
                Passo::Foto => "Buscando sua foto",
                Passo::Turmas => "Buscando faltas, avisos e materiais",
                Passo::Horas => "Buscando o horário das aulas",
            }}</p>
            {move || a.preparo_demora.get().then(|| view! {
                <p class="peq">"O SIGAA está demorando mais que o normal."</p>
                <button class="cta2 sec" on:click=move |_| a.preparo.set(None)>"Abrir com o que já chegou"</button>
            })}
        </div>
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn blocos_so_avancam() {
        let em = |passo, abertas| Andamento { passo, abertas, total: 5 }.blocos(24);
        let v: Vec<usize> = [em(Passo::Materias, 0), em(Passo::Foto, 0)]
            .into_iter()
            .chain((0..=5).map(|n| em(Passo::Turmas, n)))
            .chain([em(Passo::Horas, 5)])
            .collect();
        assert!(v.is_sorted(), "{v:?}");
        assert_eq!((v[0], *v.last().unwrap()), (0, 21));
        assert_eq!(Andamento { passo: Passo::Turmas, abertas: 0, total: 0 }.blocos(24), 16, "sem matérias");
    }
}
