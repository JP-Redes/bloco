package me.jpdev.bloco.aparelho

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Usuário e senha cifrados com AES-GCM. A chave fica no Android Keystore e não sai do aparelho. */
class Cofre(contexto: Context) {
    private val pref = contexto.applicationContext.getSharedPreferences("cofre", Context.MODE_PRIVATE)

    private fun chave(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        g.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return g.generateKey()
    }

    fun guardar(valor: String): Unit = synchronized(TRAVA) {
        val c = Cipher.getInstance(MODO)
        c.init(Cipher.ENCRYPT_MODE, chave())
        val b = c.iv + c.doFinal(valor.toByteArray(Charsets.UTF_8))
        check(pref.edit().putString(NOME, Base64.encodeToString(b, Base64.NO_WRAP)).commit())
    }

    /** null: nada salvo, ou a chave foi invalidada pelo Android (aí o que sobrou é apagado). */
    fun ler(): String? = synchronized(TRAVA) {
        val t = pref.getString(NOME, null) ?: return null
        try {
            val b = Base64.decode(t, Base64.NO_WRAP)
            val c = Cipher.getInstance(MODO)
            c.init(Cipher.DECRYPT_MODE, chave(), GCMParameterSpec(128, b, 0, IV))
            String(c.doFinal(b, IV, b.size - IV), Charsets.UTF_8)
        } catch (e: Exception) {
            apagar()
            null
        }
    }

    /** Apaga só se ainda for esta: a tela pode ter salvado outra enquanto a verificação rodava. */
    fun apagarSe(valor: String): Unit = synchronized(TRAVA) {
        if (ler() == valor) apagar()
    }

    fun apagar(): Unit = synchronized(TRAVA) {
        pref.edit().remove(NOME).commit()
        try {
            KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.deleteEntry(ALIAS)
        } catch (e: Exception) {
            // sem a chave não há o que decifrar
        }
    }

    private companion object {
        /** A tela e a verificação com o app fechado usam cofres diferentes sobre o mesmo arquivo. */
        val TRAVA = Any()
        const val ALIAS = "bloco-senha"
        const val NOME = "senha"
        const val MODO = "AES/GCM/NoPadding"
        const val IV = 12
    }
}
