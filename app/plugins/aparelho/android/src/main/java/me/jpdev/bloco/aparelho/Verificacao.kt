package me.jpdev.bloco.aparelho

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import org.json.JSONObject
import java.util.concurrent.TimeUnit

/** A biblioteca do app, chamada sem abrir a tela. */
object Nativo {
    init {
        System.loadLibrary("bloco_lib")
    }

    /** Devolve `{"apagar_senha": bool, "avisos": [{id, titulo, texto}]}`. */
    @JvmStatic
    external fun verificar(pasta: String, cache: String, versao: String, credencial: String): String
}

/** Consulta o SIGAA com o app fechado, cerca de duas vezes por dia. */
class Verificacao(c: Context, p: WorkerParameters) : Worker(c, p) {
    override fun doWork(): Result {
        if (AparelhoPlugin.visivel) return Result.success() // o app aberto já atualiza sozinho
        val vez = Avisos.vezAtual()
        val cofre = Cofre(applicationContext)
        val credencial = cofre.ler() ?: return Result.success()
        val d = { k: String -> inputData.getString(k) ?: "" }
        val r = try {
            JSONObject(Nativo.verificar(d("pasta"), d("cache"), d("versao"), credencial))
        } catch (e: Throwable) {
            return Result.success() // tenta na próxima, sem insistir no SIGAA
        }
        // enquanto lia, o aluno pode ter saído ou salvado outra senha
        if (r.optBoolean("apagar_senha")) cofre.apagarSe(credencial)
        if (isStopped) return Result.success()
        val l = r.optJSONArray("avisos") ?: return Result.success()
        for (i in 0 until l.length()) {
            val a = l.getJSONObject(i)
            Avisos.mostrarSe(vez, applicationContext, a.getInt("id"), a.getString("titulo"), a.getString("texto"))
        }
        return Result.success()
    }

    companion object {
        private const val NOME = "verificacao"

        fun ligar(c: Context, ligar: Boolean, pasta: String, cache: String, versao: String) {
            val wm = WorkManager.getInstance(c)
            if (!ligar) {
                wm.cancelUniqueWork(NOME)
                return
            }
            val t = PeriodicWorkRequestBuilder<Verificacao>(12, TimeUnit.HOURS)
                .setInitialDelay(12, TimeUnit.HOURS)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .setInputData(workDataOf("pasta" to pasta, "cache" to cache, "versao" to versao))
                .build()
            wm.enqueueUniquePeriodicWork(NOME, ExistingPeriodicWorkPolicy.UPDATE, t)
        }
    }
}
