package com.funfun.app.ui.onboarding

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.funfun.app.di.AppContainer
import com.funfun.app.ui.IdentityViewModel
import com.funfun.app.ui.components.FunAvatar
import com.funfun.app.ui.components.FunButton
import com.funfun.app.ui.components.FunButtonVariant
import com.funfun.app.ui.components.FunLoading
import com.funfun.app.ui.components.FunSmiley
import com.funfun.app.ui.components.SmileyMood
import com.funfun.app.ui.components.funShadow
import com.funfun.app.ui.theme.FunColors

/**
 * FUN IDENTITY R1 — primera apertura: el servidor genera una identidad
 * anónima (Anónimo-Adjetivo-Animal-n) y una clave de recuperación única.
 */
@Composable
fun OnboardingScreen(container: AppContainer) {
    val vm: IdentityViewModel = viewModel(initializer = { IdentityViewModel(container) })
    val state by vm.state.collectAsState()
    val canRestore by vm.canRestore.collectAsState()
    val context = LocalContext.current

    Column(
        Modifier
            .fillMaxSize()
            .background(FunColors.Yellow)
            .statusBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        when (val s = state) {
            is IdentityViewModel.State.Created -> IdentityCreated(
                name = s.name,
                recoveryKey = s.recoveryKey,
                context = context,
            )
            is IdentityViewModel.State.Busy -> {
                FunSmiley(size = 120.dp, mood = SmileyMood.LOADING)
                Spacer(Modifier.height(16.dp))
                Text("CREANDO TU IDENTIDAD...", style = MaterialTheme.typography.titleLarge)
                Spacer(Modifier.height(16.dp))
                FunLoading()
            }
            is IdentityViewModel.State.Error -> {
                FunSmiley(size = 110.dp, mood = SmileyMood.SAD)
                Spacer(Modifier.height(16.dp))
                Text("¡UPS!", style = MaterialTheme.typography.displaySmall)
                Spacer(Modifier.height(8.dp))
                Text(s.message, style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
                Spacer(Modifier.height(20.dp))
                FunButton("INTENTAR DE NUEVO") { vm.createIdentity() }
                if (canRestore) {
                    Spacer(Modifier.height(10.dp))
                    FunButton("RESTAURAR MI IDENTIDAD", variant = FunButtonVariant.GRAY) {
                        vm.restoreIdentity()
                    }
                }
            }
            else -> Welcome(canRestore = canRestore, onCreate = { vm.createIdentity() }, onRestore = { vm.restoreIdentity() })
        }
    }
}

@Composable
private fun Welcome(canRestore: Boolean, onCreate: () -> Unit, onRestore: () -> Unit) {
    FunSmiley(size = 130.dp, mood = SmileyMood.HAPPY)
    Spacer(Modifier.height(20.dp))
    Text("BIENVENIDO A FUN FUN", style = MaterialTheme.typography.displaySmall, textAlign = TextAlign.Center)
    Spacer(Modifier.height(10.dp))
    Text(
        "Sin cuentas. Sin correos. Sin algoritmos.\nSolo conversación.",
        style = MaterialTheme.typography.bodyLarge,
        textAlign = TextAlign.Center,
    )
    Spacer(Modifier.height(28.dp))
    FunButton("CREAR MI IDENTIDAD", modifier = Modifier.fillMaxWidth(), onClick = onCreate)
    if (canRestore) {
        Spacer(Modifier.height(12.dp))
        FunButton(
            "RESTAURAR MI IDENTIDAD",
            modifier = Modifier.fillMaxWidth(),
            variant = FunButtonVariant.GRAY,
            onClick = onRestore,
        )
    }
    Spacer(Modifier.height(24.dp))
    Text(
        "HECHO PARA PERSONAS,\nNO PARA ALGORITMOS.",
        style = MaterialTheme.typography.labelLarge,
        textAlign = TextAlign.Center,
    )
}

@Composable
private fun IdentityCreated(name: String, recoveryKey: String, context: Context) {
    FunSmiley(size = 100.dp, mood = SmileyMood.SURPRISED)
    Spacer(Modifier.height(16.dp))
    Text("ESTA ES TU IDENTIDAD", style = MaterialTheme.typography.titleLarge)
    Spacer(Modifier.height(16.dp))

    Row(verticalAlignment = Alignment.CenterVertically) {
        FunAvatar(name, size = 56.dp)
        Spacer(Modifier.width(12.dp))
        Text(name, style = MaterialTheme.typography.titleLarge)
    }

    Spacer(Modifier.height(20.dp))

    Box(
        Modifier
            .fillMaxWidth()
            .funShadow(6.dp)
            .background(FunColors.White)
            .border(3.dp, FunColors.Black)
            .padding(16.dp),
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
            Text("TU CLAVE DE RECUPERACIÓN", style = MaterialTheme.typography.labelLarge)
            Spacer(Modifier.height(8.dp))
            Text(recoveryKey, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(10.dp))
            Text(
                "GUÁRDALA AHORA. Es la única forma de recuperar esta identidad si borras la app.",
                style = MaterialTheme.typography.bodyMedium,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(10.dp))
            FunButton("COPIAR CLAVE", variant = FunButtonVariant.GRAY) {
                val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                clipboard.setPrimaryClip(ClipData.newPlainText("FUN FUN recovery key", recoveryKey))
            }
        }
    }

    Spacer(Modifier.height(24.dp))
    FunButton("ENTRAR A FUNACIÓN", modifier = Modifier.fillMaxWidth()) {
        // La sesión ya está guardada: MainActivity cambia de pantalla sola.
    }
}
