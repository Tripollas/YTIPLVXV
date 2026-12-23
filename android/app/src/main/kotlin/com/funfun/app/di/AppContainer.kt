package com.funfun.app.di

import android.content.Context
import com.funfun.app.data.FeedCache
import com.funfun.app.data.FunApi
import com.funfun.app.data.SecurePrefs
import com.funfun.app.data.SettingsStore

/**
 * Contenedor de dependencias (DI manual, sin reflection).
 * MVVM modular: las pantallas reciben este contenedor a través de sus ViewModels.
 */
class AppContainer(context: Context) {
    val appContext: Context = context.applicationContext
    val api = FunApi()
    val securePrefs = SecurePrefs(appContext)
    val settings = SettingsStore(appContext)
    val cache = FeedCache(appContext)
}
