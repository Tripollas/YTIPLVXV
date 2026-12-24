package com.funfun.app.ui.feed

import android.content.Intent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.ExperimentalAnimationApi
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import com.funfun.app.data.PostUi
import com.funfun.app.di.AppContainer
import com.funfun.app.ui.AnnouncementUi
import com.funfun.app.ui.FeedViewModel
import com.funfun.app.ui.MAX_POST_CHARS
import com.funfun.app.ui.components.FunAvatar
import com.funfun.app.ui.components.FunButton
import com.funfun.app.ui.components.FunButtonVariant
import com.funfun.app.ui.components.FunCard
import com.funfun.app.ui.components.FunEmptyState
import com.funfun.app.ui.components.FunLoading
import com.funfun.app.ui.components.FunSmiley
import com.funfun.app.ui.components.FunTextField
import com.funfun.app.ui.components.OnlineChip
import com.funfun.app.ui.components.SmileyMood
import com.funfun.app.ui.components.funShadow
import com.funfun.app.ui.theme.FunColors

/** Pantalla principal: banner FUN FUN + FUNACIÓN (feed global). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FeedScreen(container: AppContainer) {
    val vm: FeedViewModel = viewModel(initializer = { FeedViewModel(container) })

    val ui by vm.ui.collectAsState()
    val posts by vm.posts.collectAsState()
    val announcements by vm.announcements.collectAsState()
    val onlineUsers by vm.onlineUsers.collectAsState()
    val identityName by vm.identityName.collectAsState()
    val reducedMotion by vm.reducedMotion.collectAsState()
    val hapticsEnabled by vm.hapticsEnabled.collectAsState()

    val haptics = LocalHapticFeedback.current
    val context = LocalContext.current
    val snackbar = remember { SnackbarHostState() }
    var composer by remember { mutableStateOf("") }
    var showSettings by remember { mutableStateOf(false) }

    fun buzz() {
        if (hapticsEnabled) haptics.performHapticFeedback(HapticFeedbackType.LongPress)
    }

    fun sharePost(post: PostUi) {
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, vm.shareText(post))
        }
        context.startActivity(Intent.createChooser(send, null))
    }

    // Mensajes tipo snackbar (éxitos y errores).
    LaunchedEffect(Unit) {
        vm.events.collect { snackbar.showSnackbar(it) }
    }

    // WebSocket de presencia: conectado solo con la app en primer plano.
    val lifecycleOwner = LocalLifecycleOwner.current
    androidx.compose.runtime.DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> vm.connectWs()
                Lifecycle.Event.ON_PAUSE -> vm.disconnectWs()
                else -> {}
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    Scaffold(
        containerColor = FunColors.Yellow,
        snackbarHost = {
            SnackbarHost(snackbar) { data ->
                Box(
                    Modifier
                        .padding(8.dp)
                        .funShadow(4.dp)
                        .background(FunColors.Black)
                        .border(2.dp, FunColors.Black)
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                ) {
                    Text(data.visuals.message, color = FunColors.Yellow, style = MaterialTheme.typography.labelLarge)
                }
            }
        },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 14.dp),
        ) {
            // ----- Barra superior -----
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("FUN FUN ©", style = MaterialTheme.typography.labelLarge, modifier = Modifier.weight(1f))
                SettingsIcon(onClick = { showSettings = true })
            }

            Spacer(Modifier.height(8.dp))

            // ----- Banner FUN FUN -----
            FunBanner(reducedMotion)

            Spacer(Modifier.height(10.dp))

            // ----- Cabecera FUNACIÓN -----
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Text("FUNACIÓN.", style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                OnlineChip(onlineUsers)
            }

            Spacer(Modifier.height(10.dp))

            // ----- Compositor -----
            FunCard(Modifier.fillMaxWidth()) {
                FunTextField(
                    value = composer,
                    onValueChange = { if (it.length <= MAX_POST_CHARS) composer = it },
                    placeholder = "¿Qué tienes en la cabeza?",
                    minLines = 2,
                    maxLines = 6,
                )
                Spacer(Modifier.height(8.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            FunAvatar(identityName, size = 22.dp)
                            Spacer(Modifier.width(6.dp))
                            Text(identityName, style = MaterialTheme.typography.labelSmall)
                        }
                        if (composer.length > MAX_POST_CHARS - 200) {
                            Text("${composer.length}/$MAX_POST_CHARS", style = MaterialTheme.typography.labelSmall)
                        }
                    }
                    FunButton(
                        text = "PUBLICAR",
                        variant = FunButtonVariant.BLACK,
                        enabled = composer.isNotBlank() && !ui.publishing,
                    ) {
                        buzz()
                        vm.publish(composer) { composer = "" }
                    }
                }
            }

            Spacer(Modifier.height(12.dp))

            // ----- Feed -----
            PullToRefreshBox(
                isRefreshing = ui.refreshing,
                onRefresh = { vm.refresh() },
                modifier = Modifier.weight(1f),
            ) {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    // Anuncios oficiales (FUN BROADCAST): tarjetas fijas arriba del feed.
                    if (!ui.initialLoading) {
                        items(announcements, key = { "ann-${it.id}" }) { ann ->
                            AnnouncementCard(ann)
                        }
                    }
                    if (ui.initialLoading) {
                        item { FunLoading(Modifier.fillMaxWidth().padding(top = 32.dp), reducedMotion) }
                    } else if (ui.connectionError && posts.isEmpty()) {
                        item {
                            FunCard(Modifier.fillMaxWidth()) {
                                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
                                    FunSmiley(size = 64.dp, mood = SmileyMood.SAD, reducedMotion = reducedMotion)
                                    Spacer(Modifier.height(8.dp))
                                    Text("NO SE PUDO CONECTAR", style = MaterialTheme.typography.titleMedium)
                                    Text(
                                        "FUN FUN volverá a intentarlo cuando haya conexión.",
                                        style = MaterialTheme.typography.bodyMedium,
                                    )
                                    Spacer(Modifier.height(8.dp))
                                    FunButton("REINTENTAR") { vm.refresh() }
                                }
                            }
                        }
                    } else if (posts.isEmpty()) {
                        item {
                            FunEmptyState(
                                title = "AÚN NO HAY NADA POR AQUÍ",
                                subtitle = "Publica la primera FUN y rompe el silencio.",
                            )
                        }
                    } else {
                        items(posts, key = { it.id }) { post ->
                            PostCard(
                                vm = vm,
                                post = post,
                                reducedMotion = reducedMotion,
                                onBuzz = ::buzz,
                                onShare = ::sharePost,
                            )
                            LaunchedEffect(post.id) {
                                if (post.id == posts.lastOrNull()?.id) vm.loadMore()
                            }
                        }
                    }
                    item { Spacer(Modifier.height(24.dp)) }
                }
            }
        }
    }

    if (showSettings) {
        SettingsDialog(
            vm = vm,
            identityName = identityName,
            hapticsEnabled = hapticsEnabled,
            onDismiss = { showSettings = false },
        )
    }
}

/** Tarjeta de anuncio oficial (FUN BROADCAST): borde grueso, estilo propio. */
@Composable
private fun AnnouncementCard(ann: AnnouncementUi) {
    FunCard(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(4.dp)) {
            Text(
                "📣 ANUNCIO OFICIAL",
                style = MaterialTheme.typography.labelLarge,
            )
            Spacer(Modifier.height(6.dp))
            Text(ann.text, style = MaterialTheme.typography.bodyMedium)
        }
    }
}

@Composable
private fun SettingsIcon(onClick: () -> Unit) {
    val interaction = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    Box(
        Modifier
            .funShadow(3.dp)
            .background(FunColors.White)
            .border(2.dp, FunColors.Black)
            .androidxClickable(interaction, onClick)
            .padding(6.dp),
    ) {
        Icon(
            Icons.Filled.Settings,
            contentDescription = "Ajustes",
            tint = FunColors.Black,
            modifier = Modifier.size(20.dp),
        )
    }
}

private fun Modifier.androidxClickable(
    interactionSource: androidx.compose.foundation.interaction.MutableInteractionSource,
    onClick: () -> Unit,
): Modifier = this.then(
    Modifier.clickable(
        interactionSource = interactionSource,
        indication = null,
        onClick = onClick,
    ),
)

/** Banner amarillo de identidad: FUN FUN + BÁRBAROS FUNADOS + smiley. */
@OptIn(ExperimentalAnimationApi::class)
@Composable
private fun FunBanner(reducedMotion: Boolean) {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { shown = true }

    AnimatedVisibility(
        visible = shown,
        enter = if (reducedMotion) fadeIn() else slideInVertically(initialOffsetY = { -it }) + fadeIn(),
        exit = fadeOut(),
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .funShadow(8.dp)
                .background(FunColors.Yellow)
                .border(4.dp, FunColors.Black)
                .padding(16.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("FUN FUN", style = MaterialTheme.typography.displayLarge)
                    Text("BÁRBAROS FUNADOS.", style = MaterialTheme.typography.titleMedium)
                }
                FunSmiley(size = 76.dp, mood = SmileyMood.HAPPY, reducedMotion = reducedMotion)
            }
        }
    }
}

@Composable
private fun SettingsDialog(
    vm: FeedViewModel,
    identityName: String,
    hapticsEnabled: Boolean,
    onDismiss: () -> Unit,
) {
    var name by remember { mutableStateOf(identityName) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = FunColors.White,
        title = { Text("AJUSTES", style = MaterialTheme.typography.titleMedium) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Retroalimentación háptica", style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                    Switch(
                        checked = hapticsEnabled,
                        onCheckedChange = { vm.setHaptics(it) },
                    )
                }
                Text("TU NOMBRE PÚBLICO", style = MaterialTheme.typography.labelSmall)
                FunTextField(
                    value = name,
                    onValueChange = { if (it.length <= 24) name = it },
                    placeholder = "Nombre personalizado",
                )
                FunButton(
                    "GUARDAR NOMBRE",
                    enabled = name.isNotBlank() && name != identityName,
                    variant = FunButtonVariant.GRAY,
                ) {
                    vm.setDisplayName(name) { onDismiss() }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("CERRAR", color = FunColors.Black) }
        },
    )
}
