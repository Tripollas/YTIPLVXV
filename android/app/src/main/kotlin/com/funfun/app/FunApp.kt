package com.funfun.app

import android.app.Application
import com.funfun.app.di.AppContainer

/** FUN FUN v0.1 — aplicación. */
class FunApp : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
        container.securePrefs.load()
    }
}
