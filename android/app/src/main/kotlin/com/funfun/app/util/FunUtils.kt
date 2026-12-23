package com.funfun.app.util

import android.content.Context
import android.provider.Settings
import java.util.concurrent.TimeUnit

/** Utilidades compartidas de FUN FUN. */

/** Respeta la preferencia de accesibilidad "quitar animaciones" del sistema. */
fun isReducedMotion(context: Context): Boolean =
    Settings.Global.getFloat(
        context.contentResolver,
        Settings.Global.ANIMATOR_DURATION_SCALE,
        1f,
    ) == 0f

/** Tiempo relativo en español: "ahora", "hace 5 min", "hace 3 h", "hace 2 d". */
fun funRelativeTime(createdAtUnix: Long, nowUnix: Long = System.currentTimeMillis() / 1000): String {
    val seconds = (nowUnix - createdAtUnix).coerceAtLeast(0)
    return when {
        seconds < 60 -> "ahora"
        seconds < TimeUnit.HOURS.toSeconds(1) -> "hace ${seconds / 60} min"
        seconds < TimeUnit.DAYS.toSeconds(1) -> "hace ${seconds / 3600} h"
        seconds < TimeUnit.DAYS.toSeconds(30) -> "hace ${seconds / TimeUnit.DAYS.toSeconds(1)} d"
        else -> "hace mucho"
    }
}
