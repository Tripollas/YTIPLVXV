package com.funfun.app.util

import android.os.Build
import java.io.File

/**
 * Detección suave de entornos manipulados (FUN SECURE R2): root, emulador o
 * instrumentación (Frida). NO bloquea nada: solo marca las peticiones con la
 * cabecera X-Fun-Env-Risky para que el servidor pueda estrechar los límites
 * si así se configura. Deliberadamente conservadora — mejor un falso negativo
 * que molestar a un usuario legítimo con un teléfono rooteado de fábrica.
 */
object EnvCheck {

    @Volatile
    private var cached: Boolean? = null

    /** Resultado cacheado: se comprueba una vez por proceso. */
    fun isRisky(): Boolean {
        cached?.let { return it }
        val risky = detectRoot() || detectEmulator() || detectFrida()
        cached = risky
        return risky
    }

    private fun detectRoot(): Boolean =
        ROOT_MARKERS.any { File(it).exists() } || Build.TAGS.contains("test-keys")

    private fun detectEmulator(): Boolean =
        listOf(Build.FINGERPRINT, Build.MODEL, Build.MANUFACTURER, Build.PRODUCT).any {
            it.contains("generic", ignoreCase = true) ||
                it.contains("emulator", ignoreCase = true) ||
                it.contains("sdk_gphone", ignoreCase = true)
        }

    private fun detectFrida(): Boolean = FRIDA_MARKERS.any { File(it).exists() }

    private val ROOT_MARKERS = listOf(
        "/system/bin/su",
        "/system/xbin/su",
        "/sbin/su",
        "/system/app/Superuser.apk",
        "/system/bin/magisk",
        "/data/adb/magisk",
    )

    private val FRIDA_MARKERS = listOf(
        "/data/local/tmp/frida-server",
        "/system/bin/frida-server",
    )
}
