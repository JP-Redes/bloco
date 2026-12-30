//! Conversa com o lado nativo. No modo demonstração nada sai daqui: as respostas vêm de `demo`.
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sigaa::agenda::HoraAula;
use sigaa::contrato::*;
use sigaa::erro::{Erro, Resultado, TipoErro};
use sigaa::tipos::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = convertFileSrc)]
    fn convert_file_src(caminho: &str) -> String;
}

/// Falso no navegador comum, onde só a demonstração funciona.
pub fn nativo() -> bool {
    js_sys::Reflect::has(&js_sys::global(), &"__TAURI__".into()).unwrap_or(false)
}

fn ler<T: DeserializeOwned>(v: &JsValue) -> Option<T> {
    // comando sem resposta devolve null
    let s = js_sys::JSON::stringify(v).ok().and_then(|s| s.as_string()).unwrap_or_else(|| "null".into());
    serde_json::from_str(&s).ok()
}
async fn chamar<T: DeserializeOwned>(cmd: &str, args: Value) -> Resultado<T> {
    let interno = || Erro::novo(TipoErro::Outro, "Algo deu errado no aplicativo.");
    if !nativo() {
        return Err(Erro::novo(TipoErro::Outro, "Só funciona no aplicativo instalado."));
    }
    let a = js_sys::JSON::parse(&args.to_string()).map_err(|_| interno())?;
    match invoke(cmd, a).await {
        Ok(v) => ler(&v).ok_or_else(interno),
        Err(e) => Err(ler(&e).unwrap_or_else(interno)),
    }
}
fn j(v: &impl Serialize) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

pub async fn iniciar() -> Resultado<Inicio> {
    chamar("iniciar", json!({})).await
}
pub async fn entrar(usuario: &str, senha: &str, salvar: bool) -> Resultado<()> {
    chamar("entrar", json!({ "usuario": usuario, "senha": senha, "salvar": salvar })).await
}
pub async fn entrar_salva() -> Resultado<()> {
    chamar("entrar_salva", json!({})).await
}
pub async fn esquecer_senha() -> Resultado<()> {
    chamar("esquecer_senha", json!({})).await
}
pub async fn sair() -> Resultado<()> {
    chamar("sair", json!({})).await
}
pub async fn dados() -> Resultado<Guardado> {
    chamar("dados", json!({})).await
}
pub async fn detalhe(turma: &str) -> Resultado<DetalheTurma> {
    chamar("detalhe", json!({ "turma": turma })).await
}
pub async fn horas() -> Resultado<Vec<HoraAula>> {
    chamar("horas", json!({})).await
}
pub async fn semestres() -> Resultado<Semestres> {
    chamar("semestres", json!({})).await
}
pub async fn extras(turma: &str, secoes: &[SecaoTurma]) -> Resultado<TurmaExtras> {
    chamar("extras", json!({ "turma": turma, "secoes": secoes })).await
}
pub async fn dados_pessoais() -> Resultado<DadosPessoais> {
    chamar("dados_pessoais", json!({})).await
}
/// Imagem pronta para `src` ("data:image/…").
pub async fn foto(f: &FotoRef) -> Resultado<String> {
    chamar("foto", json!({ "foto": f })).await
}
pub async fn material(turma: &str, id: &str, titulo: &str, modo: Modo) -> Resultado<Aberto> {
    chamar("material", json!({ "turma": turma, "id": id, "titulo": titulo, "modo": modo })).await
}
pub async fn compartilhar(caminho: &str) -> Resultado<()> {
    chamar("compartilhar", json!({ "caminho": caminho })).await
}
pub fn endereco(caminho: &str) -> String {
    convert_file_src(caminho)
}
pub async fn documento(tipo: &str) -> Resultado<()> {
    chamar("documento", json!({ "tipo": tipo })).await
}
pub async fn abrir_link(url: &str) -> Resultado<()> {
    chamar("abrir_link", json!({ "url": url })).await
}
pub async fn gravar_pessoal(p: &Pessoal) -> Resultado<()> {
    chamar("gravar_pessoal", json!({ "pessoal": j(p) })).await
}
pub async fn gravar_preferencias(p: &Preferencias) -> Resultado<()> {
    chamar("gravar_preferencias", json!({ "preferencias": j(p) })).await
}
pub async fn situacao() -> Resultado<Situacao> {
    chamar("situacao", json!({})).await
}
pub async fn atualizacao(forcar: bool) -> Resultado<Option<Atualizacao>> {
    chamar("atualizacao", json!({ "forcar": forcar })).await
}
pub async fn adiar(versao: &str) -> Resultado<()> {
    chamar("adiar", json!({ "versao": versao })).await
}
pub async fn novidades(novas: bool) -> Resultado<Vec<String>> {
    chamar("novidades", json!({ "novas": novas })).await
}
pub async fn novidades_vistas() -> Resultado<()> {
    chamar("novidades_vistas", json!({})).await
}
