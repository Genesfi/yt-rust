package com.ytrust.android.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class SecureSessionStore(context: Context) {
    private val prefs = context.getSharedPreferences("yt_rust_secure_session", Context.MODE_PRIVATE)

    @Volatile
    private var cachedSecretKey: SecretKey? = null

    private fun getOrCreateKey(): SecretKey {
        cachedSecretKey?.let { return it }
        synchronized(this) {
            cachedSecretKey?.let { return it }
            val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
            val existing = ks.getKey(KEY_ALIAS, null) as? SecretKey
            if (existing != null) {
                cachedSecretKey = existing
                return existing
            }

            val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
            val spec = KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
            gen.init(spec)
            return gen.generateKey().also { cachedSecretKey = it }
        }
    }

    fun saveCookie(cookie: String) = saveSecret(PREF_COOKIE_KEY, cookie)

    fun loadCookie(): String? = loadSecret(PREF_COOKIE_KEY)

    fun saveSecret(name: String, plaintext: String) {
        if (plaintext.isBlank()) {
            prefs.edit()
                .remove("${name}_iv")
                .remove("${name}_data")
                .apply()
            return
        }
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val encrypted = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val ivB64 = Base64.encodeToString(cipher.iv, Base64.NO_WRAP)
        val dataB64 = Base64.encodeToString(encrypted, Base64.NO_WRAP)
        prefs.edit()
            .putString("${name}_iv", ivB64)
            .putString("${name}_data", dataB64)
            .apply()
    }

    fun loadSecret(name: String): String? {
        val ivB64 = prefs.getString("${name}_iv", null) ?: return null
        val dataB64 = prefs.getString("${name}_data", null) ?: return null
        return runCatching {
            val iv = Base64.decode(ivB64, Base64.NO_WRAP)
            val data = Base64.decode(dataB64, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, getOrCreateKey(), GCMParameterSpec(128, iv))
            String(cipher.doFinal(data), Charsets.UTF_8)
        }.getOrNull()
    }

    fun clear() {
        prefs.edit()
            .remove("${PREF_COOKIE_KEY}_iv")
            .remove("${PREF_COOKIE_KEY}_data")
            .remove("accounts_iv")
            .remove("accounts_data")
            .remove("active_index_iv")
            .remove("active_index_data")
            .remove("active_page_id_iv")
            .remove("active_page_id_data")
            .apply()
    }

    companion object {
        private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
        private const val KEY_ALIAS = "yt_rust_session_aes_key"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"
        private const val PREF_COOKIE_KEY = "cookie"
    }
}
