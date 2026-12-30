//! Telas e o endereço de cada uma. O endereço entra no histórico, e é isso que faz o botão voltar funcionar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Secao {
    Presenca,
    Aulas,
    Plano,
    Turma,
}
impl Secao {
    pub const TODAS: [(Self, &'static str, &'static str); 4] = [
        (Self::Presenca, "presenca", "Presença e notas"),
        (Self::Aulas, "aulas", "Aulas"),
        (Self::Plano, "plano", "Plano"),
        (Self::Turma, "turma", "Turma"),
    ];
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rota {
    Inicio,
    Hoje,
    Semana,
    Materias,
    Materia(String, Secao),
    Boletim,
    Entregas,
    Avisos,
    Perfil,
    Pessoais,
}
impl Rota {
    pub fn texto(&self) -> String {
        match self {
            Self::Inicio => "inicio".into(),
            Self::Hoje => "hoje".into(),
            Self::Semana => "semana".into(),
            Self::Materias => "materias".into(),
            Self::Materia(id, s) => {
                let n = Secao::TODAS.iter().find(|x| x.0 == *s).map_or("", |x| x.1);
                format!("materia/{id}/{n}")
            }
            Self::Boletim => "boletim".into(),
            Self::Entregas => "entregas".into(),
            Self::Avisos => "avisos".into(),
            Self::Perfil => "perfil".into(),
            Self::Pessoais => "pessoais".into(),
        }
    }
    pub fn ler(s: &str) -> Self {
        let mut p = s.trim_start_matches('#').split('/');
        match (p.next().unwrap_or(""), p.next(), p.next()) {
            ("materia", Some(id), s) => {
                let s = Secao::TODAS.iter().find(|x| Some(x.1) == s).map_or(Secao::Presenca, |x| x.0);
                Self::Materia(id.into(), s)
            }
            ("hoje", ..) => Self::Hoje,
            ("semana", ..) => Self::Semana,
            ("materias", ..) => Self::Materias,
            ("boletim", ..) => Self::Boletim,
            ("entregas", ..) => Self::Entregas,
            ("avisos", ..) => Self::Avisos,
            ("perfil", ..) => Self::Perfil,
            ("pessoais", ..) => Self::Pessoais,
            _ => Self::Inicio,
        }
    }
    /// Aba acesa na barra de baixo.
    pub fn aba(&self) -> Self {
        match self {
            Self::Materia(..) | Self::Boletim | Self::Materias => Self::Materias,
            Self::Semana => Self::Semana,
            Self::Entregas => Self::Entregas,
            _ => Self::Hoje,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn ida_e_volta() {
        for r in [Rota::Inicio, Rota::Hoje, Rota::Pessoais, Rota::Materia("redes-2026-1".into(), Secao::Turma)] {
            assert_eq!(Rota::ler(&format!("#{}", r.texto())), r);
        }
        assert_eq!(Rota::ler("#materia/x"), Rota::Materia("x".into(), Secao::Presenca));
        assert_eq!(Rota::ler("#qualquer"), Rota::Inicio);
    }
}
