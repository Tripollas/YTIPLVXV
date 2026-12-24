package com.funfun.app.data

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.security.SecureRandom

/**
 * FUN SECURE R1/R2 — credenciales locales cifradas con Android Keystore.
 *
 * - Token de sesión y clave de recuperación se guardan en
 *   EncryptedSharedPreferences (clave maestra AES-256-GCM del Keystore).
 * - El id de dispositivo (propio, aleatorio) y la frase de paso de la caché
 *   cifrada también viven aquí, cifrados en reposo.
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
    private var cachedDeviceId: String? = null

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

    /**
     * Id de dispositivo propio (FUN SECURE R2): 128 bits aleatorios generados
     * una sola vez por instalación y guardados cifrados. NO es un identificador
     * del teléfono (sin IMEI ni nada del sistema): solo sirve para que el
     * servidor vincule la sesión a este dispositivo y detecte tokens robados.
     */
    val deviceId: String
        get() {
            cachedDeviceId?.let { return it }
            val id = prefs.getString(KEY_DEVICE, null) ?: newRandomHex(16).also {
                prefs.edit().putString(KEY_DEVICE, it).apply()
            }
            cachedDeviceId = id
            return id
        }

    /**
     * Frase de paso de la caché local cifrada (SQLCipher): 256 bits aleatorios
     * generados una vez por instalación. Si se perdiera, la caché se borra y
     * se re-descarga; nada crítico vive en ella.
     */
    fun dbPassphrase(): ByteArray {
        val existing = prefs.getString(KEY_DB_PASS, null)
        val hex = existing ?: newRandomHex(32).also {
            prefs.edit().putString(KEY_DB_PASS, it).apply()
        }
        return hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
    }

    /** Borra las credenciales de identidad (la identidad sigue en el servidor). */
    fun clear() {
        // Conserva el id de dispositivo y la frase de la caché: son estables
        // por instalación y NO son credenciales de identidad.
        prefs.edit()
            .remove(KEY_TOKEN)
            .remove(KEY_RECOVERY)
            .apply()
        _sessionToken.value = null
    }

    private fun newRandomHex(bytes: Int): String {
        val raw = ByteArray(bytes)
        SecureRandom().nextBytes(raw)
        return raw.joinToString("") { "%02x".format(it) }
    }

    companion object {
        private const val KEY_TOKEN = "session_token"
        private const val KEY_RECOVERY = "recovery_key"
        private const val KEY_DEVICE = "device_id"
        private const val KEY_DB_PASS = "cache_db_pass"
    }
}
