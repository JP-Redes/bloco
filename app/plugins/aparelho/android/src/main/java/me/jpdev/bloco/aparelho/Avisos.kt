package me.jpdev.bloco.aparelho

import android.Manifest
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.time.LocalDateTime
import java.time.ZoneId

/** Mostra e agenda notificações. O que avisar é decidido no Rust. */
object Avisos {
    private const val CANAL = "avisos"
    private const val GUARDADOS = "lembretes"

    /** Muda quando os avisos de uma conta são limpos: o que foi lido antes disso não é mais mostrado. */
    private var vez = 0

    @Synchronized
    fun vezAtual() = vez

    /** Ao sair ou trocar de conta: some o que está na barra e o que estava agendado. */
    @Synchronized
    fun limpar(c: Context) {
        vez++
        agendar(c, JSONArray())
        NotificationManagerCompat.from(c).cancelAll()
    }

    @Synchronized
    fun mostrarSe(vez: Int, c: Context, id: Int, titulo: String, texto: String) {
        if (vez == this.vez) mostrar(c, id, titulo, texto)
    }

    fun permitido(c: Context): Boolean =
        Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(c, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    fun mostrar(c: Context, id: Int, titulo: String, texto: String) {
        if (!permitido(c)) return
        val nm = c.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        nm.createNotificationChannel(NotificationChannel(CANAL, "Avisos do Bloco", NotificationManager.IMPORTANCE_DEFAULT))
        val abrir = c.packageManager.getLaunchIntentForPackage(c.packageName)?.let {
            PendingIntent.getActivity(c, 0, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        }
        val n = NotificationCompat.Builder(c, CANAL)
            .setSmallIcon(R.drawable.aviso_bloco)
            .setContentTitle(titulo)
            .setContentText(texto.replace("\n", ", "))
            .setStyle(NotificationCompat.BigTextStyle().bigText(texto))
            // fora da tela bloqueada: PRIVATE mostraria matéria, sala e faltas em celulares que exibem tudo ali
            .setVisibility(NotificationCompat.VISIBILITY_SECRET)
            .setContentIntent(abrir)
            .setAutoCancel(true)
            .build()
        try {
            NotificationManagerCompat.from(c).notify(id, n)
        } catch (e: SecurityException) {
            // permissão retirada nas configurações
        }
    }

    private fun pref(c: Context) = c.applicationContext.getSharedPreferences("avisos", Context.MODE_PRIVATE)

    private fun alarme(c: Context, l: JSONObject): PendingIntent =
        PendingIntent.getBroadcast(
            c, l.getInt("id"),
            Intent(c, LembreteReceiver::class.java)
                .putExtra("id", l.getInt("id"))
                .putExtra("titulo", l.getString("titulo"))
                .putExtra("texto", l.getString("texto")),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

    /** Troca todos os lembretes agendados por estes. */
    fun agendar(c: Context, novos: JSONArray) {
        val am = c.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val velhos = JSONArray(pref(c).getString(GUARDADOS, "[]"))
        for (i in 0 until velhos.length()) am.cancel(alarme(c, velhos.getJSONObject(i)))
        pref(c).edit().putString(GUARDADOS, novos.toString()).apply()
        val agora = System.currentTimeMillis()
        for (i in 0 until novos.length()) {
            val l = novos.getJSONObject(i)
            val q = LocalDateTime.parse(l.getString("quando")).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
            // sem hora exata: o Android junta com outros alarmes, e não precisa de permissão especial
            if (q > agora) am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, q, alarme(c, l))
        }
    }

    /** O Android esquece os alarmes ao reiniciar. */
    fun reagendar(c: Context) = agendar(c, JSONArray(pref(c).getString(GUARDADOS, "[]")))
}

class LembreteReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        Avisos.mostrar(c, i.getIntExtra("id", 0), i.getStringExtra("titulo") ?: return, i.getStringExtra("texto") ?: "")
    }
}

class ReinicioReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        if (i.action == Intent.ACTION_BOOT_COMPLETED || i.action == Intent.ACTION_MY_PACKAGE_REPLACED) Avisos.reagendar(c)
    }
}
