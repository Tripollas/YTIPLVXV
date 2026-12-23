package com.funfun.app.ui.feed

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.funfun.app.data.CommentUi
import com.funfun.app.data.PostUi
import com.funfun.app.ui.FeedViewModel
import com.funfun.app.ui.MAX_COMMENT_CHARS
import com.funfun.app.ui.MAX_POST_CHARS
import com.funfun.app.ui.components.FunAvatar
import com.funfun.app.ui.components.FunButton
import com.funfun.app.ui.components.FunButtonVariant
import com.funfun.app.ui.components.FunCard
import com.funfun.app.ui.components.FunLoading
import com.funfun.app.ui.components.FunTextField
import com.funfun.app.ui.components.VoteButtons
import com.funfun.app.ui.components.funShadow
import com.funfun.app.ui.theme.FunColors
import com.funfun.app.util.funRelativeTime
import kotlinx.coroutines.launch

/** Tarjeta de publicación: votos, menú de acciones y comentarios expandibles. */
@Composable
fun PostCard(
    vm: FeedViewModel,
    post: PostUi,
    reducedMotion: Boolean,
    onBuzz: () -> Unit,
    onShare: (PostUi) -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    var showComments by remember { mutableStateOf(false) }
    var showReport by remember { mutableStateOf(false) }
    var showDelete by remember { mutableStateOf(false) }
    var showEdit by remember { mutableStateOf(false) }
    var showBlock by remember { mutableStateOf(false) }

    val isMine = post.authorId == vm.currentUserId

    FunCard(Modifier.fillMaxWidth()) {
        // ----- Cabecera -----
        Row(verticalAlignment = Alignment.CenterVertically) {
            FunAvatar(post.authorName)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(post.authorName, style = MaterialTheme.typography.titleMedium)
                Text(
                    text = "Publicación" + (if (post.editedAt > 0) " · editada" else "") +
                        " · ${funRelativeTime(post.createdAt)}",
                    style = MaterialTheme.typography.labelSmall,
                )
            }
            Box {
                Icon(
                    Icons.Filled.MoreVert,
                    contentDescription = "Más opciones",
                    modifier = Modifier
                        .size(24.dp)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                        ) { menuOpen = true },
                    tint = FunColors.Black,
                )
                DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                    DropdownMenuItem(text = { Text("COMPARTIR") }, onClick = {
                        menuOpen = false
                        onShare(post)
                    })
                    if (isMine) {
                        DropdownMenuItem(text = { Text("EDITAR") }, onClick = {
                            menuOpen = false
                            showEdit = true
                        })
                        DropdownMenuItem(text = { Text("ELIMINAR") }, onClick = {
                            menuOpen = false
                            showDelete = true
                        })
                    } else {
                        DropdownMenuItem(text = { Text("REPORTAR") }, onClick = {
                            menuOpen = false
                            showReport = true
                        })
                        DropdownMenuItem(text = { Text("BLOQUEAR AUTOR") }, onClick = {
                            menuOpen = false
                            showBlock = true
                        })
                    }
                }
            }
        }

        Spacer(Modifier.height(10.dp))

        // ----- Contenido -----
        Text(post.content, style = MaterialTheme.typography.bodyLarge)

        Spacer(Modifier.height(12.dp))

        // ----- Votos + comentarios -----
        Row(verticalAlignment = Alignment.CenterVertically) {
            VoteButtons(post = post, onVote = {
                onBuzz()
                vm.vote(post, it)
            })
            Spacer(Modifier.weight(1f))
            Box(
                modifier = Modifier
                    .funShadow(4.dp)
                    .background(FunColors.White)
                    .border(3.dp, FunColors.Black)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) { showComments = !showComments }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("${post.commentCount}", style = MaterialTheme.typography.labelLarge)
                    Icon(
                        imageVector = if (showComments) Icons.Filled.KeyboardArrowUp else Icons.Filled.KeyboardArrowDown,
                        contentDescription = "Ver comentarios",
                        tint = FunColors.Black,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }

        // ----- Sección de comentarios (expansión suave) -----
        AnimatedVisibility(
            visible = showComments,
            enter = expandVertically() + fadeIn(),
            exit = shrinkVertically() + fadeOut(),
        ) {
            CommentsSection(vm, post, onBuzz)
        }
    }

    // ----- Diálogos -----
    if (showReport) {
        ReportDialog(
            title = "REPORTAR PUBLICACIÓN",
            onDismiss = { showReport = false },
            onConfirm = { reason ->
                showReport = false
                vm.reportPost(post.id, reason)
            },
        )
    }
    if (showDelete) {
        ConfirmDialog(
            title = "ELIMINAR PUBLICACIÓN",
            message = "Esta acción no se puede deshacer. ¿Eliminarla?",
            confirmLabel = "ELIMINAR",
            onDismiss = { showDelete = false },
            onConfirm = {
                showDelete = false
                vm.deletePost(post)
            },
        )
    }
    if (showEdit) {
        EditDialog(
            title = "EDITAR PUBLICACIÓN",
            initial = post.content,
            maxChars = MAX_POST_CHARS,
            onDismiss = { showEdit = false },
            onSave = { newContent ->
                showEdit = false
                vm.editPost(post, newContent) {}
            },
        )
    }
    if (showBlock) {
        ConfirmDialog(
            title = "BLOQUEAR AUTOR",
            message = "${post.authorName} desaparecerá de tu FUNACIÓN. Puedes desbloquearlo cuando quieras.",
            confirmLabel = "BLOQUEAR",
            onDismiss = { showBlock = false },
            onConfirm = {
                showBlock = false
                vm.block(post.authorId)
            },
        )
    }
}

// =====================================================================
// Comentarios
// =====================================================================

@Composable
private fun CommentsSection(vm: FeedViewModel, post: PostUi, onBuzz: () -> Unit) {
    var comments by remember(post.id) { mutableStateOf(listOf<CommentUi>()) }
    var nextCursor by remember(post.id) { mutableStateOf<String?>(null) }
    var hasMore by remember(post.id) { mutableStateOf(false) }
    var loading by remember(post.id) { mutableStateOf(true) }
    var input by remember(post.id) { mutableStateOf("") }
    var replyTo by remember(post.id) { mutableStateOf<CommentUi?>(null) }
    var reportTarget by remember(post.id) { mutableStateOf<CommentUi?>(null) }
    var menuFor by remember(post.id) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    LaunchedEffectOnce(post.id) {
        vm.loadComments(post.id)?.let { page ->
            comments = page.comments
            nextCursor = page.nextCursor
            hasMore = page.hasMore
        }
        loading = false
    }

    Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (loading) {
            FunLoading()
        } else {
            comments.forEach { comment ->
                CommentItem(
                    vm = vm,
                    comment = comment,
                    menuOpen = menuFor == comment.id,
                    onMenu = { menuFor = if (menuFor == comment.id) null else comment.id },
                    onReply = {
                        replyTo = comment
                        menuFor = null
                    },
                    onDelete = {
                        menuFor = null
                        vm.deleteComment(comment)
                    },
                    onReport = {
                        menuFor = null
                        reportTarget = comment
                    },
                )
            }
            if (hasMore) {
                FunButton(
                    text = "CARGAR MÁS COMENTARIOS",
                    variant = FunButtonVariant.GRAY,
                ) {
                    scope.launch {
                        vm.loadComments(post.id, nextCursor)?.let { page ->
                            comments = comments + page.comments.filter { loaded ->
                                comments.none { it.id == loaded.id }
                            }
                            nextCursor = page.nextCursor
                            hasMore = page.hasMore
                        }
                    }
                }
            }
        }

        // Campo para escribir comentario / respuesta
        replyTo?.let { target ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "RESPONDIENDO A ${target.authorName.uppercase()}",
                    style = MaterialTheme.typography.labelSmall,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    "CANCELAR",
                    style = MaterialTheme.typography.labelSmall,
                    modifier = Modifier.clickable { replyTo = null },
                )
            }
        }
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FunTextField(
                value = input,
                onValueChange = { if (it.length <= MAX_COMMENT_CHARS) input = it },
                placeholder = if (replyTo == null) "Escribe un comentario" else "Escribe una respuesta",
                modifier = Modifier.weight(1f),
                maxLines = 3,
            )
            FunButton(text = "ENVIAR", variant = FunButtonVariant.BLACK, enabled = input.isNotBlank()) {
                onBuzz()
                vm.addComment(post.id, replyTo?.id, input) { added ->
                    comments = comments + added
                    input = ""
                    replyTo = null
                }
            }
        }
    }

    reportTarget?.let { target ->
        ReportDialog(
            title = "REPORTAR COMENTARIO",
            onDismiss = { reportTarget = null },
            onConfirm = { reason ->
                reportTarget = null
                vm.reportComment(target.id, reason)
            },
        )
    }
}

/** Pequeño wrapper para ejecutar un efecto una única vez por clave. */
@Composable
private fun LaunchedEffectOnce(key: Any, block: suspend () -> Unit) {
    androidx.compose.runtime.LaunchedEffect(key) { block() }
}

@Composable
private fun CommentItem(
    vm: FeedViewModel,
    comment: CommentUi,
    menuOpen: Boolean,
    onMenu: () -> Unit,
    onReply: () -> Unit,
    onDelete: () -> Unit,
    onReport: () -> Unit,
) {
    val isMine = comment.authorId == vm.currentUserId
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
        FunAvatar(comment.authorName, size = 32.dp)
        Spacer(Modifier.width(8.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(comment.authorName, style = MaterialTheme.typography.labelMedium, modifier = Modifier.weight(1f))
                if (!comment.deleted) {
                    Box {
                        Text(
                            "⋮",
                            style = MaterialTheme.typography.titleMedium,
                            modifier = Modifier.clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null,
                            ) { onMenu() },
                        )
                        DropdownMenu(expanded = menuOpen, onDismissRequest = { onMenu() }) {
                            DropdownMenuItem(text = { Text("RESPONDER") }, onClick = onReply)
                            if (isMine) {
                                DropdownMenuItem(text = { Text("ELIMINAR") }, onClick = onDelete)
                            } else {
                                DropdownMenuItem(text = { Text("REPORTAR") }, onClick = onReport)
                            }
                        }
                    }
                }
            }
            Text(
                text = if (comment.deleted) "comentario eliminado" else comment.content,
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                funRelativeTime(comment.createdAt),
                style = MaterialTheme.typography.labelSmall,
            )
        }
    }
}

// =====================================================================
// Diálogos reutilizables
// =====================================================================

private val REPORT_REASONS = listOf(
    1 to "Es spam",
    2 to "Acoso o abuso",
    3 to "Contenido ofensivo",
    4 to "Riesgo para menores",
    5 to "Otro motivo",
)

@Composable
fun ReportDialog(title: String, onDismiss: () -> Unit, onConfirm: (Int) -> Unit) {
    var selected by remember { mutableStateOf(0) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = FunColors.White,
        title = { Text(title, style = MaterialTheme.typography.titleMedium) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                REPORT_REASONS.forEach { (id, label) ->
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { selected = id }
                            .padding(vertical = 4.dp),
                    ) {
                        Box(
                            Modifier
                                .size(16.dp)
                                .background(if (selected == id) FunColors.Yellow else FunColors.White)
                                .border(2.dp, FunColors.Black),
                        )
                        Spacer(Modifier.width(10.dp))
                        Text(label, style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }
        },
        confirmButton = {
            FunButton("REPORTAR", enabled = selected != 0, variant = FunButtonVariant.BLACK) {
                onConfirm(selected)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("CANCELAR", color = FunColors.Black) }
        },
    )
}

@Composable
fun ConfirmDialog(
    title: String,
    message: String,
    confirmLabel: String,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = FunColors.White,
        title = { Text(title, style = MaterialTheme.typography.titleMedium) },
        text = { Text(message, style = MaterialTheme.typography.bodyMedium) },
        confirmButton = {
            FunButton(confirmLabel, variant = FunButtonVariant.BLACK) { onConfirm() }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("CANCELAR", color = FunColors.Black) }
        },
    )
}

@Composable
fun EditDialog(
    title: String,
    initial: String,
    maxChars: Int,
    onDismiss: () -> Unit,
    onSave: (String) -> Unit,
) {
    var text by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = FunColors.White,
        title = { Text(title, style = MaterialTheme.typography.titleMedium) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                FunTextField(
                    value = text,
                    onValueChange = { if (it.length <= maxChars) text = it },
                    placeholder = "Nuevo contenido",
                    minLines = 3,
                    maxLines = 8,
                )
                Text(
                    "${text.length}/$maxChars",
                    style = MaterialTheme.typography.labelSmall,
                )
            }
        },
        confirmButton = {
            FunButton("GUARDAR", enabled = text.isNotBlank(), variant = FunButtonVariant.BLACK) {
                onSave(text)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("CANCELAR", color = FunColors.Black) }
        },
    )
}
