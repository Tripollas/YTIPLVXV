package com.funfun.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import com.funfun.app.di.AppContainer
import com.funfun.app.ui.feed.FeedScreen
import com.funfun.app.ui.onboarding.OnboardingScreen
import com.funfun.app.ui.theme.FunColors
import com.funfun.app.ui.theme.FunTheme

/**
 * FUN FUN v0.1 — actividad única.
 * Decide entre onboarding (creación de identidad) y FUNACIÓN (feed).
 */
class MainActivity : ComponentActivity() {

    private lateinit var container: AppContainer

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        container = (application as FunApp).container

        setContent {
            FunTheme {
                val token by container.securePrefs.sessionToken.collectAsState()
                Surface(
                    color = FunColors.Yellow,
                    modifier = Modifier.fillMaxSize(),
                ) {
                    if (token.isNullOrBlank()) {
                        OnboardingScreen(container)
                    } else {
                        FeedScreen(container)
                    }
                }
            }
        }
    }
}
