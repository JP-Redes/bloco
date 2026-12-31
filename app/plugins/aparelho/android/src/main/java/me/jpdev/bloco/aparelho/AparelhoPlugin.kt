package me.jpdev.bloco.aparelho

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.SystemClock
import android.print.PrintAttributes
import android.print.PrintManager
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.lang.ref.WeakReference

@InvokeArg
class ValorArgs {
    lateinit var valor: String
}

@InvokeArg
class ArquivoArgs {
    lateinit var caminho: String
    lateinit var mime: String
}

@InvokeArg
class LinkArgs {
    lateinit var url: String
}

@InvokeArg
class ImprimirArgs {
    lateinit var html: String
    lateinit var nome: String
}

@InvokeArg
class LembreteArgs {
    var id: Int = 0
    var quando: String = ""
    var titulo: String = ""
    var texto: String = ""
}

@InvokeArg
class AgendarArgs {
    var lembretes: Array<LembreteArgs> = arrayOf()
}

@InvokeArg
class SegundoPlanoArgs {
    var ligar: Boolean = false
    var pasta: String = ""
    var cache: String = ""
    var versao: String = ""
}

@InvokeArg
class TemaArgs {
    var claro: Boolean = false
}

@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "avisos")])
class AparelhoPlugin(activity: Activity) : Plugin(activity) {
    companion object {
        @Volatile
        var visivel = false
    }

    private val cofre = Cofre(activity)
    private var claro = false
    private var atual: Activity = activity
    private var telaComVoltar: WeakReference<ComponentActivity>? = null

    /** Segura a WebView enquanto o Android gera o PDF. */
    private var impressao: WebView? = null

    override fun load(webView: WebView) {
        super.load(webView)
        visivel = true
        webView.overScrollMode = View.OVER_SCROLL_NEVER
        preparar()
    }

    private fun interfaceDe(v: View?): WebView? = when (v) {
        is WebView -> v
        is ViewGroup -> (0 until v.childCount).firstNotNullOfOrNull { interfaceDe(v.getChildAt(it)) }
        else -> null
    }

    /**
     * O botão voltar pergunta à interface se há tela ou folha para fechar.
     * É ligado em cada tela que o Android cria: o Tauri só liga o dele na primeira, e nas outras o app sairia.
     */
    private fun ligarVoltar() {
        val tela = atual as? ComponentActivity ?: return
        if (telaComVoltar?.get() === tela) return
        telaComVoltar = WeakReference(tela)
        tela.onBackPressedDispatcher.addCallback(tela, object : OnBackPressedCallback(true) {
            private var pedido = 0L

            private fun sair(motivo: String) {
                Log.i("BlocoVoltar", "saiu: $motivo")
                pedido = 0
                isEnabled = false
                tela.onBackPressedDispatcher.onBackPressed()
                isEnabled = true
            }

            override fun handleOnBackPressed() {
                val agora = SystemClock.uptimeMillis()
                if (pedido != 0L) {
                    // sem resposta: se só está lenta, espera; se travou, o segundo toque sai do app
                    if (agora - pedido > 1500) sair("interface sem resposta")
                    return
                }
                val web = interfaceDe(tela.findViewById(android.R.id.content)) ?: return sair("sem interface")
                pedido = agora
                web.evaluateJavascript("!!window.blocoVoltar && window.blocoVoltar()") {
                    if (pedido == agora) {
                        if (it == "true") pedido = 0 else sair("resposta $it")
                    }
                }
            }
        })
    }

    /** O Android pode criar outra tela no mesmo processo (letra maior, sair com voltar e reabrir). */
    override fun onResume(activity: AppCompatActivity) {
        atual = activity
        visivel = true
        preparar()
    }

    override fun onStop(activity: AppCompatActivity) {
        if (activity === atual) visivel = false
    }

    /** Barras do sistema e teclado: o app ocupa só o espaço livre. */
    private fun preparar() {
        val raiz = atual.findViewById<View>(android.R.id.content)
        interfaceDe(raiz)?.overScrollMode = View.OVER_SCROLL_NEVER
        ligarVoltar()
        ViewCompat.setOnApplyWindowInsetsListener(raiz) { v, i ->
            val b = i.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
            )
            v.setPadding(b.left, b.top, b.right, b.bottom)
            WindowInsetsCompat.CONSUMED
        }
        ViewCompat.requestApplyInsets(raiz)
        pintar(claro)
    }

    /** O padrão do Android segue o tema do celular, não o do app: por isso o estilo é dito aqui. */
    private fun pintar(claro: Boolean) {
        this.claro = claro
        val activity = atual
        val t = Color.TRANSPARENT
        val barras = if (claro) SystemBarStyle.light(t, t) else SystemBarStyle.dark(t)
        (activity as? ComponentActivity)?.enableEdgeToEdge(barras, barras)
        activity.window.decorView.setBackgroundColor(Color.parseColor(if (claro) "#eef6ec" else "#0c2b1d"))
        WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
            isAppearanceLightStatusBars = claro
            isAppearanceLightNavigationBars = claro
        }
    }

    /** Responde uma vez, com erro genérico: detalhe do Android não sai daqui. */
    private fun fazer(invoke: Invoke, f: () -> JSObject?) {
        val r = try {
            f() ?: JSObject()
        } catch (e: Exception) {
            invoke.reject("falhou")
            return
        }
        invoke.resolve(r)
    }

    @Command
    fun cofreGuardar(invoke: Invoke) = fazer(invoke) {
        cofre.guardar(invoke.parseArgs(ValorArgs::class.java).valor)
        null
    }

    @Command
    fun cofreLer(invoke: Invoke) = fazer(invoke) {
        JSObject().apply { cofre.ler()?.let { put("valor", it) } }
    }

    @Command
    fun cofreApagar(invoke: Invoke) = fazer(invoke) {
        cofre.apagar()
        null
    }

    private fun uri(caminho: String): Uri =
        FileProvider.getUriForFile(atual, "${atual.packageName}.arquivos", File(caminho))

    @Command
    fun abrir(invoke: Invoke) = fazer(invoke) {
        val a = invoke.parseArgs(ArquivoArgs::class.java)
        val i = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri(a.caminho), a.mime)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try {
            atual.startActivity(i)
        } catch (e: ActivityNotFoundException) {
            enviar(a) // nenhum leitor instalado: oferece salvar ou mandar para outro app
        }
        null
    }

    private fun enviar(a: ArquivoArgs) {
        val u = uri(a.caminho)
        val i = Intent(Intent.ACTION_SEND)
            .setType(a.mime)
            .putExtra(Intent.EXTRA_STREAM, u)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        i.clipData = android.content.ClipData.newRawUri("", u)
        atual.startActivity(Intent.createChooser(i, null))
    }

    @Command
    fun compartilhar(invoke: Invoke) = fazer(invoke) {
        enviar(invoke.parseArgs(ArquivoArgs::class.java))
        null
    }

    @Command
    fun abrirLink(invoke: Invoke) = fazer(invoke) {
        val u = Uri.parse(invoke.parseArgs(LinkArgs::class.java).url)
        require(u.scheme == "https" || u.scheme == "http")
        atual.startActivity(Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE))
        null
    }

    /** Imprime em PDF numa WebView à parte: sem JavaScript, sem rede e sem acesso a arquivos. */
    @Command
    fun imprimir(invoke: Invoke) {
        val a = invoke.parseArgs(ImprimirArgs::class.java)
        atual.runOnUiThread {
            fazer(invoke) {
                val w = WebView(atual)
                w.settings.apply {
                    javaScriptEnabled = false
                    blockNetworkLoads = true
                    allowFileAccess = false
                    allowContentAccess = false
                }
                w.webViewClient = object : WebViewClient() {
                    private var feito = false

                    override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest) = true

                    override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? =
                        if (r.url.scheme == "data" || r.url.toString() == "about:blank") null
                        else WebResourceResponse("text/plain", "utf-8", null)

                    override fun onPageFinished(v: WebView, url: String?) {
                        if (feito) return
                        feito = true
                        val pm = atual.getSystemService(Context.PRINT_SERVICE) as PrintManager
                        pm.print(a.nome, v.createPrintDocumentAdapter(a.nome), PrintAttributes.Builder().build())
                    }
                }
                impressao = w
                w.loadDataWithBaseURL(null, a.html, "text/html", "utf-8", null)
                null
            }
        }
    }

    @Command
    fun permitirAvisos(invoke: Invoke) {
        if (Avisos.permitido(atual)) {
            invoke.resolve(JSObject().apply { put("ok", true) })
        } else {
            requestPermissionForAlias("avisos", invoke, "respostaAvisos")
        }
    }

    @PermissionCallback
    fun respostaAvisos(invoke: Invoke) {
        invoke.resolve(JSObject().apply { put("ok", Avisos.permitido(atual)) })
    }

    @Command
    fun agendar(invoke: Invoke) = fazer(invoke) {
        val l = JSONArray()
        for (x in invoke.parseArgs(AgendarArgs::class.java).lembretes) {
            l.put(JSONObject().put("id", x.id).put("quando", x.quando).put("titulo", x.titulo).put("texto", x.texto))
        }
        Avisos.agendar(atual, l)
        null
    }

    @Command
    fun limparAvisos(invoke: Invoke) = fazer(invoke) {
        Avisos.limpar(atual)
        null
    }

    @Command
    fun segundoPlano(invoke: Invoke) = fazer(invoke) {
        val a = invoke.parseArgs(SegundoPlanoArgs::class.java)
        Verificacao.ligar(atual, a.ligar, a.pasta, a.cache, a.versao)
        null
    }

    @Command
    fun tema(invoke: Invoke) {
        val claro = invoke.parseArgs(TemaArgs::class.java).claro
        atual.runOnUiThread { pintar(claro) }
        invoke.resolve(JSObject())
    }
}
