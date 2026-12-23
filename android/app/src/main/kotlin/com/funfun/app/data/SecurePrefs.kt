package com.funfun.app.data

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * FUN SECURE R1 — credenciales locales cifradas con Android Keystore.
 *
 * - Token de sesión y clave de recuperación se guardan en
 *   EncryptedSharedPreferences (clave maestra AES-256-GCM del Keystore).
 * - No se guardan IMEI, teléfono, identificadores publicitarios ni datos personales.
 */
class SecurePrefs(context: Context) {

    private val prefs: SharedPreferences by lazy {
        val masterKey = MasterKey.Builder(context)
            .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
            .build()
        EncryptedSharedPreferences.create(
            context,
            "funfun_secure_prefs",
            masterKey,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }

    private val _sessionToken = MutableStateFlow<String?>(null)

    /** Flujo observable del token (la UI decide si mostrar onboarding). */
    val sessionToken: StateFlow<String?> = _sessionToken.asStateFlow()

    /** Carga el token persistido al arrancar la app. */
    fun load() {
        _sessionToken.value = prefs.getString(KEY_TOKEN, null)
    }

    fun currentToken(): String? = _sessionToken.value

    fun saveSession(token: String) {
        prefs.edit().putString(KEY_TOKEN, token).apply()
        _sessionToken.value = token
    }

    fun recoveryKey(): String? = prefs.getString(KEY_RECOVERY, null)

    fun saveRecoveryKey(key: String) {
        prefs.edit().putString(KEY_RECOVERY, key).apply()
    }

    /** Borra las credenciales locales (la identidad sigue existiendo en el servidor). */
    fun clear() {
        prefs.edit().clear().apply()
        _sessionToken.value = null
    }

    companion object {
        private const val KEY_TOKEN = "session_token"
        private const val KEY_RECOVERY = "recovery_key"
    }
}
