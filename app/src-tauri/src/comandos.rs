use crate::Ap;
use base64::{Engine, engine::general_purpose::STANDARD};
use nucleo::{DocumentoPronto, Nucleo};
use sigaa::agenda::{Data, HoraAula, data_local};
use sigaa::cliente::TipoDocumento;
use sigaa::contrato::*;
use sigaa::erro::{Erro, Resultado, TipoErro};
use sigaa::tipos::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_aparelho::SegundoPlano;

type N<'a> = State<'a, Arc<Nucleo>>;
type A<'a> = State<'a, Ap>;

/// Refaz os lembretes de entrega. Falha aqui não atrapalha quem chamou.
fn agendar(n: &Nucleo, a: &Ap) {
    // `lembretes` recebe a data de hoje; o Android descarta sozinho o que já passou da hora
    let hoje = hoje_no_brasil();
    let _ = a.agendar(&n.lembretes(hoje.0, hoje.1));
}
/// Data em UTC-3. Serve só para escolher o que agendar: quem decide a hora é o relógio do aparelho.
fn hoje_no_brasil() -> (Data, u16) {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    data_local(s, -3)
}
fn segundo_plano(app: &AppHandle, n: &Nucleo, a: &Ap) {
    let texto = |p: tauri::Result<PathBuf>| p.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let _ = a.segundo_plano(&SegundoPlano {
        ligar: n.preferencias().segundo_plano() && n.iniciar().conta,
        pasta: texto(app.path().app_data_dir()),
        cache: texto(app.path().app_cache_dir()),
        versao: app.package_info().version.to_string(),
    });
}

#[tauri::command]
pub async fn iniciar(app: AppHandle, n: N<'_>, a: A<'_>) -> Resultado<Inicio> {
    let _ = a.tema(n.preferencias().tema_claro);
    segundo_plano(&app, &n, &a);
    Ok(n.iniciar())
}
#[tauri::command]
pub async fn entrar(app: AppHandle, n: N<'_>, a: A<'_>, usuario: String, senha: String, salvar: bool) -> Resultado<()> {
    if n.entrar(&usuario, &senha, salvar).await? {
        let _ = a.limpar_avisos();
    }
    segundo_plano(&app, &n, &a);
    Ok(())
}
#[tauri::command]
pub async fn entrar_salva(app: AppHandle, n: N<'_>, a: A<'_>) -> Resultado<()> {
    if n.entrar_salva().await? {
        let _ = a.limpar_avisos();
    }
    segundo_plano(&app, &n, &a);
    Ok(())
}
#[tauri::command]
pub async fn esquecer_senha(n: N<'_>) -> Resultado<()> {
    n.esquecer_senha()
}
#[tauri::command]
pub async fn sair(app: AppHandle, n: N<'_>, a: A<'_>) -> Resultado<()> {
    n.sair();
    segundo_plano(&app, &n, &a);
    let _ = a.limpar_avisos();
    Ok(())
}

#[tauri::command]
pub async fn dados(n: N<'_>, a: A<'_>) -> Resultado<Guardado> {
    let g = n.dados().await?;
    agendar(&n, &a);
    Ok(g)
}
#[tauri::command]
pub async fn detalhe(n: N<'_>, turma: String) -> Resultado<DetalheTurma> {
    n.detalhe(&turma).await
}
#[tauri::command]
pub async fn horas(n: N<'_>) -> Resultado<Vec<HoraAula>> {
    n.horas().await
}
#[tauri::command]
pub async fn semestres(n: N<'_>) -> Resultado<Semestres> {
    n.semestres().await
}
#[tauri::command]
pub async fn extras(n: N<'_>, turma: String, secoes: Vec<SecaoTurma>) -> Resultado<TurmaExtras> {
    n.extras(&turma, secoes).await
}
#[tauri::command]
pub async fn dados_pessoais(n: N<'_>) -> Resultado<DadosPessoais> {
    n.dados_pessoais().await
}
#[tauri::command]
pub async fn foto(n: N<'_>, foto: FotoRef) -> Resultado<String> {
    let f = n.foto(foto).await?;
    Ok(format!("data:{};base64,{}", f.mime, STANDARD.encode(f.corpo)))
}

#[tauri::command]
pub async fn material(n: N<'_>, a: A<'_>, turma: String, id: String, titulo: String, modo: Modo) -> Resultado<Aberto> {
    let b = n.baixar(&turma, &id, &titulo).await?;
    let caminho = b.caminho.to_string_lossy().into_owned();
    match modo {
        Modo::Salvar => a.compartilhar(&b.caminho, &b.mime)?,
        Modo::Abrir if b.mime.starts_with("image/") && b.mime != "image/svg+xml" => {
            return Ok(Aberto::Imagem { caminho });
        }
        Modo::Abrir if b.mime.starts_with("video/") => return Ok(Aberto::Video { caminho }),
        Modo::Abrir => a.abrir(&b.caminho, &b.mime)?,
    }
    Ok(Aberto::Fora)
}
/// Só o que o próprio app baixou: a interface não escolhe arquivos do aparelho.
fn do_cache(app: &AppHandle, caminho: &str) -> Resultado<PathBuf> {
    let nao = || Erro::nao_encontrado("O arquivo não está mais no aparelho. Baixe de novo.");
    let raiz = app.path().app_cache_dir().map_err(|_| nao())?.join("arquivos").canonicalize().map_err(|_| nao())?;
    let p = Path::new(caminho).canonicalize().map_err(|_| nao())?;
    if p.starts_with(&raiz) && p.is_file() { Ok(PathBuf::from(caminho)) } else { Err(nao()) }
}
#[tauri::command]
pub async fn compartilhar(app: AppHandle, a: A<'_>, caminho: String) -> Resultado<()> {
    let p = do_cache(&app, &caminho)?;
    let nome = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (_, mime) = nucleo::arquivos::nome_e_tipo(&nome, None, "application/octet-stream");
    a.compartilhar(&p, &mime)
}
#[tauri::command]
pub async fn documento(n: N<'_>, a: A<'_>, tipo: TipoDocumento) -> Resultado<()> {
    match n.documento(tipo).await? {
        DocumentoPronto::Pdf(b) => a.abrir(&b.caminho, &b.mime),
        DocumentoPronto::Html(h) => a.imprimir(&h, "Comprovante de matrícula"),
    }
}
/// Só http e https: nada de `intent:`, `file:` ou `javascript:` vindo de uma página.
#[tauri::command]
pub async fn abrir_link(a: A<'_>, url: String) -> Resultado<()> {
    let u = url::Url::parse(url.trim()).ok().filter(|u| ["http", "https"].contains(&u.scheme()) && u.host().is_some());
    a.abrir_link(u.ok_or_else(|| Erro::novo(TipoErro::Outro, "Link não suportado."))?.as_str())
}

#[tauri::command]
pub async fn gravar_pessoal(n: N<'_>, a: A<'_>, pessoal: Pessoal) -> Resultado<()> {
    n.gravar_pessoal(pessoal)?;
    agendar(&n, &a);
    Ok(())
}
#[tauri::command]
pub async fn gravar_preferencias(app: AppHandle, n: N<'_>, a: A<'_>, preferencias: Preferencias) -> Resultado<()> {
    let antes = n.preferencias();
    let p = preferencias;
    let ligou = (p.avisar_entregas && !antes.avisar_entregas)
        || (p.avisar_faltas && !antes.avisar_faltas)
        || (p.avisar_sala && !antes.avisar_sala);
    if ligou && !a.permitir_avisos()? {
        return Err(Erro::novo(
            TipoErro::Outro,
            "O Android não deixou o Bloco notificar. Libere nas configurações do celular.",
        ));
    }
    n.gravar_preferencias(&p)?;
    if p.tema_claro != antes.tema_claro {
        let _ = a.tema(p.tema_claro);
    }
    agendar(&n, &a);
    segundo_plano(&app, &n, &a);
    Ok(())
}

#[tauri::command]
pub async fn situacao(n: N<'_>) -> Resultado<Situacao> {
    Ok(n.situacao().await)
}
#[tauri::command]
pub async fn atualizacao(n: N<'_>, forcar: bool) -> Resultado<Option<Atualizacao>> {
    n.atualizacao(forcar).await
}
#[tauri::command]
pub async fn adiar(n: N<'_>, versao: String) -> Resultado<()> {
    n.adiar(&versao);
    Ok(())
}
#[tauri::command]
pub async fn novidades(n: N<'_>, novas: bool) -> Resultado<Vec<String>> {
    n.novidades(novas).await
}
#[tauri::command]
pub async fn novidades_vistas(n: N<'_>) -> Resultado<()> {
    n.novidades_vistas();
    Ok(())
}
