//! O que passa entre a interface (WebAssembly) e o núcleo (nativo). Os dois lados usam estes mesmos tipos.
use crate::agenda::{HoraAula, Marcacao};
use crate::tipos::{AvisoMural, Dados, DetalheTurma};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferencias {
    pub tema_claro: bool,
    pub avisar_faltas: bool,
    pub avisar_entregas: bool,
    pub avisar_sala: bool,
}
impl Preferencias {
    /// Avisos que dependem de consultar o SIGAA com o app fechado.
    pub fn segundo_plano(&self) -> bool {
        self.avisar_faltas || self.avisar_sala
    }
}

/// Última leitura do SIGAA, guardada no aparelho. Nunca tem dados de colegas.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guardado {
    pub dados: Dados,
    pub detalhes: Vec<DetalheTurma>,
    /// Segundos desde 1970.
    pub atualizado_em: i64,
    /// Hora das aulas lida do SIGAA; `horas_de` é o semestre em que a leitura foi tentada.
    pub horas: Vec<HoraAula>,
    pub horas_de: String,
}

/// O que é do aluno, por conta. Fica no aparelho mesmo depois de sair.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pessoal {
    pub marcacoes: Vec<Marcacao>,
    /// Ids das tarefas do SIGAA marcadas como feitas. Vale só no aparelho.
    pub feitas: BTreeSet<String>,
    /// Horas digitadas pelo aluno; quando existem, valem no lugar das do SIGAA.
    pub horas: Vec<HoraAula>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inicio {
    pub versao: String,
    pub preferencias: Preferencias,
    /// Há uma conta aberta neste aparelho.
    pub conta: bool,
    /// Usuário da senha salva, para oferecer a entrada sem digitar.
    pub salva: Option<String>,
    pub guardado: Option<Guardado>,
    pub pessoal: Pessoal,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoSigaa {
    #[default]
    Desconhecido,
    NoAr,
    Fora,
    SemInternet,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Situacao {
    pub sigaa: EstadoSigaa,
    /// Primeira falha vista neste aparelho (segundos desde 1970).
    pub desde: Option<i64>,
    pub avisos: Vec<AvisoMural>,
}
impl Situacao {
    pub fn login_bloqueado(&self) -> bool {
        self.sigaa == EstadoSigaa::Fora || self.avisos.iter().any(|a| a.bloqueia_login)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Atualizacao {
    pub versao: String,
    pub url: String,
    pub notas: Vec<String>,
}

/// O que a interface faz com o material depois de baixado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "como")]
pub enum Aberto {
    /// Mostrar dentro do app.
    Imagem {
        caminho: String,
    },
    Video {
        caminho: String,
    },
    /// Entregue a outro app do celular.
    Fora,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    Abrir,
    Salvar,
}

/// Lembrete agendado no aparelho.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lembrete {
    pub id: i32,
    /// Hora local, "2026-11-30T08:00". Vazio: agora.
    pub quando: String,
    pub titulo: String,
    pub texto: String,
}
