//! Dados lidos do SIGAA. Campo de texto vazio significa "o SIGAA não mostrou", nunca zero.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notas {
    pub u1: String,
    pub u2: String,
    pub rec: String,
    pub resultado: String,
    pub faltas: String,
    pub situacao: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Turno {
    Manha,
    Tarde,
    Noite,
}
impl Turno {
    pub fn nome(self) -> &'static str {
        match self {
            Turno::Manha => "manhã",
            Turno::Tarde => "tarde",
            Turno::Noite => "noite",
        }
    }
}

/// Um código do SIGAA: `7N12` = sábado, noite, aulas 1 e 2. Dias: 1 = segunda … 6 = sábado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Horario {
    pub dias: Vec<u8>,
    pub turno: Turno,
    pub aulas: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aviso {
    pub data: String,
    pub texto: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Turma {
    pub id: String,
    pub nome: String,
    /// Códigos de horário como o SIGAA mostra: "3N1234 · 7N12".
    pub codigo: String,
    pub horarios: Vec<Horario>,
    /// "Ter e Sáb noite".
    pub dias: String,
    pub local: String,
    /// "03/08 – 18/12".
    pub periodo: String,
    /// Posição na paleta de cores do app.
    pub cor: usize,
    pub aviso: Option<Aviso>,
    pub notas: Option<Notas>,
    /// Do semestre atual, mas já saiu do portal: só consulta.
    pub encerrada: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tarefa {
    pub id: String,
    pub turma_id: String,
    pub turma: String,
    pub tipo: String,
    pub nome: String,
    /// "30/11/2026 23:59" ou "30/11/2026".
    pub prazo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FotoRef {
    pub id: String,
    pub key: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aluno {
    pub nome: String,
    pub matricula: String,
    pub curso: String,
    pub campus: String,
    pub nivel: String,
    pub status: String,
    pub entrada: String,
    pub mc: String,
    pub ira: String,
    pub semestre: String,
    pub foto: Option<FotoRef>,
    pub integralizado: String,
    pub ch_pendente: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Disciplina {
    pub codigo: String,
    pub nome: String,
    pub notas: Notas,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Periodo {
    pub semestre: String,
    pub disciplinas: Vec<Disciplina>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dados {
    pub aluno: Aluno,
    pub turmas: Vec<Turma>,
    pub tarefas: Vec<Tarefa>,
    pub historico: Vec<Periodo>,
    pub encerradas: Vec<Turma>,
    /// Entre um semestre e outro o SIGAA já mostra o novo, ainda sem turmas. Este é o último que teve.
    pub ultimo: Option<SemestreTurmas>,
}
impl Dados {
    /// Turmas mostradas como as do momento: em andamento, encerradas no semestre e, sem nenhuma, as do último.
    pub fn todas(&self) -> impl Iterator<Item = &Turma> {
        self.turmas.iter().chain(&self.encerradas).chain(self.ultimo.iter().flat_map(|u| &u.turmas))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemestreTurmas {
    pub semestre: String,
    pub turmas: Vec<Turma>,
}

/// O semestre atual e as turmas de cada um, do mais recente para o mais antigo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Semestres {
    pub atual: String,
    pub semestres: Vec<SemestreTurmas>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiaFrequencia {
    pub data: String,
    pub situacao: String,
    pub faltas: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frequencia {
    pub presencas: String,
    pub aulas_registradas: String,
    pub pct_registradas: String,
    pub aulas_ch: String,
    pub pct_ch: String,
    pub dias: Vec<DiaFrequencia>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Avaliacoes {
    pub av1: String,
    pub av2: String,
    pub av3: String,
    pub nota: String,
    pub reposicao: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Andamento {
    pub ministradas: String,
    pub total: String,
    pub pct: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoItem {
    Arquivo,
    Link,
    Video,
    /// Envio de tarefa no SIGAA: não baixa nada.
    Tarefa,
    Outro,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemTopico {
    pub titulo: String,
    pub tipo: TipoItem,
    pub descricao: Option<String>,
    pub url: Option<String>,
    /// Id do material no SIGAA, para baixar.
    pub arquivo: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Topico {
    pub titulo: String,
    pub inicio: String,
    pub fim: String,
    pub descricao: Option<String>,
    pub itens: Vec<ItemTopico>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Novidade {
    pub data: String,
    pub texto: String,
}

/// O que só existe dentro da turma virtual. `None`: a página não abriu ou não foi entendida.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetalheTurma {
    pub turma_id: String,
    pub frequencia: Option<Frequencia>,
    pub avaliacoes: Option<Avaliacoes>,
    pub andamento: Option<Andamento>,
    pub topicos: Option<Vec<Topico>>,
    pub novidades: Vec<Novidade>,
    pub professores: Vec<String>,
}
impl DetalheTurma {
    /// A turma nem abriu.
    pub fn vazio(&self) -> bool {
        self.frequencia.is_none() && self.avaliacoes.is_none() && self.andamento.is_none() && self.topicos.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Docente {
    pub nome: String,
    pub departamento: Option<String>,
    pub formacao: Option<String>,
    pub usuario: Option<String>,
    pub email: Option<String>,
    pub foto: Option<FotoRef>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Discente {
    pub nome: String,
    pub curso: Option<String>,
    pub matricula: Option<String>,
    pub usuario: Option<String>,
    pub email: Option<String>,
    pub foto: Option<FotoRef>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Participantes {
    pub docentes: Vec<Docente>,
    pub discentes: Vec<Discente>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cronograma {
    pub inicio: String,
    pub fim: String,
    pub descricao: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Referencia {
    pub tipo: String,
    pub descricao: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanoEnsino {
    pub metodologia: Option<String>,
    pub avaliacao: Option<String>,
    pub atendimento: Option<String>,
    pub cronograma: Vec<Cronograma>,
    pub avaliacoes: Vec<DataAvaliacao>,
    pub basicas: Vec<Referencia>,
    pub complementares: Vec<Referencia>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataAvaliacao {
    pub data: String,
    pub hora: String,
    pub descricao: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Noticia {
    pub titulo: String,
    pub data: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TarefaTurma {
    pub titulo: String,
    pub periodo: String,
    pub nota: bool,
    pub envios: u32,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Programa {
    pub componente: Option<String>,
    pub carga_horaria: Option<String>,
    pub unidade: Option<String>,
    pub tipo: Option<String>,
    pub modalidade: Option<String>,
    pub periodo: Option<String>,
    pub ementa: Option<String>,
    pub objetivos: Option<String>,
    pub conteudo: Option<String>,
}

/// Páginas da turma buscadas só quando o aluno abre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SecaoTurma {
    Participantes,
    Plano,
    Avaliacoes,
    Noticias,
    Tarefas,
    Programa,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TurmaExtras {
    pub participantes: Option<Participantes>,
    pub plano: Option<PlanoEnsino>,
    pub avaliacoes: Option<Vec<DataAvaliacao>>,
    pub noticias: Option<Vec<Noticia>>,
    pub tarefas: Option<Vec<TarefaTurma>>,
    pub programa: Option<Programa>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampoPerfil {
    pub rotulo: String,
    pub valor: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecaoPerfil {
    pub titulo: String,
    pub campos: Vec<CampoPerfil>,
}
/// "Meus Dados Pessoais". Documentos (CPF, RG…) já saem mascarados do leitor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DadosPessoais {
    pub secoes: Vec<SecaoPerfil>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvisoMural {
    pub titulo: String,
    pub texto: String,
    pub previsao: Option<String>,
    /// RFC 3339.
    pub inicio: Option<String>,
    pub fim: Option<String>,
    /// Já começou; antes disso é um aviso antecipado.
    pub ativo: bool,
    pub bloqueia_login: bool,
}
