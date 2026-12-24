package com.funfun.app.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.funfun.app.data.ApiException
import com.funfun.app.data.CommentUi
import com.funfun.app.data.PostUi
import com.funfun.app.data.toEntity
import com.funfun.app.data.toUi
import com.funfun.app.di.AppContainer
import com.funfun.app.proto.IdentityResponse
import com.funfun.app.proto.TargetType
import com.funfun.app.util.PowSolver
import com.funfun.app.util.isReducedMotion
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.util.UUID

/** Mensajes de error amables (nunca tecnicismos). */
fun friendlyError(e: Exception): String {
    val api = e as? ApiException
        ?: return "No hay conexión con FUN FUN. Revisa tu internet e inténtalo de nuevo."
    return when (api.code) {
        "rate_limited" -> "Vas demasiado rápido. Espera un momento e inténtalo de nuevo."
        "banned" -> api.message
        "not_found" -> "Eso ya no existe."
        "conflict" -> "Ya publicaste ese mismo contenido hace poco. Cambia el texto e inténtalo de nuevo."
        "maintenance" -> "Las publicaciones están pausadas un momento. Vuelve a intentarlo en un rato."
        // Error genérico e indistinguible (filtro de palabras incluido): nunca
        // se revela la causa para evitar tanteos.
        "internal" -> "Se ha producido un error al enviar tu funa. Inténtalo de nuevo."
        else -> api.message
    }
}

/** Máximo de caracteres por publicación (espejo del límite por defecto del servidor). */
const val MAX_POST_CHARS = 2000
const val MAX_COMMENT_CHARS = 500

/** Anuncio oficial del feed (FUN BROADCAST): lo escribe el panel, la app solo lo lee. */
data class AnnouncementUi(val id: String, val text: String)

// =====================================================================
// FUN IDENTITY R1
// =====================================================================

class IdentityViewModel(private val container: AppContainer) : ViewModel() {

    sealed interface State {
        data object Idle : State
        data object Busy : State
        data class Created(val name: String, val recoveryKey: String) : State
        data class Error(val message: String) : State
    }

    private val _state = MutableStateFlow<State>(State.Idle)
    val state: StateFlow<State> = _state.asStateFlow()

    /** ¿Existe una clave de recuperación guardada para restaurar? */
    val canRestore = MutableStateFlow(container.securePrefs.recoveryKey() != null)

    fun createIdentity() {
        if (_state.value is State.Busy) return
        _state.value = State.Busy
        viewModelScope.launch {
            try {
                storeIdentity(container.api.createIdentity())
            } catch (e: Exception) {
                _state.value = State.Error(friendlyError(e))
            }
        }
    }

    fun restoreIdentity() {
        val key = container.securePrefs.recoveryKey() ?: return
        if (_state.value is State.Busy) return
        _state.value = State.Busy
        viewModelScope.launch {
            try {
                storeIdentity(container.api.restoreIdentity(key))
            } catch (e: Exception) {
                _state.value = State.Error(friendlyError(e))
            }
        }
    }

    private suspend fun storeIdentity(identity: IdentityResponse) {
        val user = identity.user
        container.securePrefs.saveSession(identity.sessionToken)
        container.securePrefs.saveRecoveryKey(identity.recoveryKey)
        container.settings.saveIdentity(user.id, user.displayName, user.isCustomName)
        _state.value = State.Created(user.displayName, identity.recoveryKey)
    }
}

// =====================================================================
// FUNACIÓN R1 + FUN VOTE R1 + FUN COMMENTS R1 + presencia
// =====================================================================

data class FeedUiState(
    val initialLoading: Boolean = false,
    val refreshing: Boolean = false,
    val publishing: Boolean = false,
    val connectionError: Boolean = false,
)

class FeedViewModel(private val container: AppContainer) : ViewModel() {

    private val api = container.api

    /** Feed desde la caché local (funciona sin conexión). */
    val posts: StateFlow<List<PostUi>> = container.cache.posts
        .map { list -> list.map { it.toUi() } }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    private val _ui = MutableStateFlow(FeedUiState())
    val ui: StateFlow<FeedUiState> = _ui.asStateFlow()

    val onlineUsers = MutableStateFlow(0)
    /** Anuncios oficiales del feed (FUN BROADCAST): tarjetas fijas de solo lectura. */
    val announcements = MutableStateFlow<List<AnnouncementUi>>(emptyList())
    val identityName = MutableStateFlow("")
    private var userId = ""
    val currentUserId: String get() = userId
    val hapticsEnabled = MutableStateFlow(true)
    val reducedMotion = MutableStateFlow(false)

    private val _events = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val events: SharedFlow<String> = _events.asSharedFlow()

    private var nextCursor: String? = null
    private var hasMore = true
    private var loadingPage = false

    // WebSocket de presencia (solo en primer plano).
    private var wsJob: Job? = null
    @Volatile private var wsClosed = true

    init {
        viewModelScope.launch {
            container.settings.settings.collect {
                userId = it.userId
                identityName.value = it.displayName
                hapticsEnabled.value = it.hapticsEnabled
            }
        }
        reducedMotion.value = isReducedMotion(container.appContext)
        refresh(initial = true)
    }

    private fun token(): String? = container.securePrefs.currentToken()

    // ---------- Feed ----------

    fun refresh(initial: Boolean = false) {
        val t = token() ?: return
        _ui.value = _ui.value.copy(initialLoading = initial, refreshing = !initial)
        viewModelScope.launch {
            try {
                val resp = api.listPosts(t, null, 20)
                nextCursor = if (resp.hasMore) resp.nextCursor else null
                hasMore = resp.hasMore
                onlineUsers.value = resp.onlineUsers
                announcements.value = resp.announcementsList.map {
                    AnnouncementUi(it.id, it.text)
                }
                container.cache.replaceAll(resp.postsList.map { it.toUi().toEntity() })
                _ui.value = _ui.value.copy(connectionError = false)
            } catch (e: Exception) {
                handleFailure(e)
            } finally {
                _ui.value = _ui.value.copy(initialLoading = false, refreshing = false)
            }
        }
    }

    /** Paginación automática al llegar al final de la lista. */
    fun loadMore() {
        val t = token() ?: return
        if (!hasMore || loadingPage || nextCursor == null) return
        loadingPage = true
        viewModelScope.launch {
            try {
                val resp = api.listPosts(t, nextCursor, 20)
                nextCursor = if (resp.hasMore) resp.nextCursor else null
                hasMore = resp.hasMore
                container.cache.upsert(resp.postsList.map { it.toUi().toEntity() })
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            } finally {
                loadingPage = false
            }
        }
    }

    // ---------- Publicaciones ----------

    fun publish(text: String, onPublished: () -> Unit) {
        val t = token() ?: return
        val content = text.trim()
        if (content.isEmpty() || _ui.value.publishing) return
        if (content.length > MAX_POST_CHARS) {
            viewModelScope.launch { _events.emit("Máximo $MAX_POST_CHARS caracteres por publicación") }
            return
        }
        _ui.value = _ui.value.copy(publishing = true)
        viewModelScope.launch {
            try {
                // FUN SECURE R2 — PoW: se pide el desafío, se resuelve en el
                // móvil (<1 s para una persona) y se adjunta a la publicación.
                // Para un spammer que publica miles por segundo, inviable.
                val challenge = api.getPowChallenge(t)
                val nonce = if (challenge.difficultyBits > 0) {
                    PowSolver.solve(challenge.salt, challenge.challengeId, challenge.difficultyBits)
                } else {
                    0L // PoW desactivado en el servidor
                }
                // Idempotencia: un reintento de red no crea duplicados.
                val post = api.createPost(
                    t,
                    content,
                    UUID.randomUUID().toString(),
                    challenge.challengeId,
                    nonce,
                )
                container.cache.upsert(listOf(post.toUi().toEntity()))
                _ui.value = _ui.value.copy(publishing = false)
                onPublished()
                _events.emit("¡PUBLICADO!")
            } catch (e: Exception) {
                _ui.value = _ui.value.copy(publishing = false)
                _events.emit(friendlyError(e))
            }
        }
    }

    fun deletePost(post: PostUi) {
        val t = token() ?: return
        viewModelScope.launch {
            try {
                api.deletePost(t, post.id)
                container.cache.delete(post.id)
                _events.emit("PUBLICACIÓN ELIMINADA")
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun editPost(post: PostUi, content: String, onDone: () -> Unit) {
        val t = token() ?: return
        val text = content.trim()
        if (text.isEmpty() || text.length > MAX_POST_CHARS) return
        viewModelScope.launch {
            try {
                val updated = api.editPost(t, post.id, text)
                container.cache.updateContent(post.id, updated.content, updated.editedAtUnix)
                _events.emit("PUBLICACIÓN EDITADA")
                onDone()
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun shareText(post: PostUi): String = "Mira esta FUN en FUN FUN: funfun://post/${post.id}"

    // ---------- Votos (optimistas con reversión) ----------

    fun vote(post: PostUi, requested: Int) {
        val t = token() ?: return
        val target = if (post.myVote == requested) 0 else requested
        val oldUp = post.upvotes
        val oldDown = post.downvotes
        val oldVote = post.myVote

        val deltaUp = (if (target == 1) 1 else 0) - (if (post.myVote == 1) 1 else 0)
        val deltaDown = (if (target == -1) 1 else 0) - (if (post.myVote == -1) 1 else 0)
        val newUp = (post.upvotes + deltaUp).coerceAtLeast(0)
        val newDown = (post.downvotes + deltaDown).coerceAtLeast(0)

        viewModelScope.launch {
            // Actualización optimista…
            container.cache.updateVotes(post.id, newUp, newDown, target)
            try {
                // …y reconciliación con la verdad del servidor.
                val updated = api.vote(t, post.id, target)
                container.cache.updateVotes(post.id, updated.upvotes, updated.downvotes, updated.myVote)
            } catch (e: Exception) {
                // Reversión si la operación falla.
                container.cache.updateVotes(post.id, oldUp, oldDown, oldVote)
                _events.emit(friendlyError(e))
            }
        }
    }

    // ---------- Comentarios ----------

    data class CommentPage(val comments: List<CommentUi>, val nextCursor: String?, val hasMore: Boolean)

    suspend fun loadComments(postId: String, cursor: String? = null): CommentPage? {
        val t = token() ?: return null
        return try {
            val resp = api.listComments(t, postId, cursor, 50)
            CommentPage(resp.commentsList.map { it.toUi() }, resp.nextCursor, resp.hasMore)
        } catch (e: Exception) {
            _events.emit(friendlyError(e))
            null
        }
    }

    fun addComment(postId: String, parentId: String?, text: String, onAdded: (CommentUi) -> Unit) {
        val t = token() ?: return
        val content = text.trim()
        if (content.isEmpty() || content.length > MAX_COMMENT_CHARS) return
        viewModelScope.launch {
            try {
                val comment = api.createComment(t, postId, parentId, content, UUID.randomUUID().toString())
                val current = container.cache.currentCommentCount(postId) ?: 0
                container.cache.updateCommentCount(postId, current + 1)
                onAdded(comment.toUi())
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun deleteComment(comment: CommentUi) {
        val t = token() ?: return
        viewModelScope.launch {
            try {
                api.deleteComment(t, comment.id)
                val current = container.cache.currentCommentCount(comment.postId) ?: 1
                container.cache.updateCommentCount(comment.postId, (current - 1).coerceAtLeast(0))
                _events.emit("COMENTARIO ELIMINADO")
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    // ---------- FUN GUARD R1 ----------

    fun reportPost(postId: String, reason: Int) {
        val t = token() ?: return
        viewModelScope.launch {
            try {
                api.report(t, TargetType.TARGET_TYPE_POST, postId, reason)
                _events.emit("REPORTE ENVIADO")
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun reportComment(commentId: String, reason: Int) {
        val t = token() ?: return
        viewModelScope.launch {
            try {
                api.report(t, TargetType.TARGET_TYPE_COMMENT, commentId, reason)
                _events.emit("REPORTE ENVIADO")
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun block(userIdToBlock: String) {
        val t = token() ?: return
        viewModelScope.launch {
            try {
                api.block(t, userIdToBlock)
                _events.emit("AUTOR BLOQUEADO")
                refresh()
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun setDisplayName(name: String, onDone: () -> Unit) {
        val t = token() ?: return
        viewModelScope.launch {
            try {
                val user = api.setName(t, name.trim())
                container.settings.saveIdentity(user.id, user.displayName, user.isCustomName)
                _events.emit("IDENTIDAD ACTUALIZADA")
                onDone()
            } catch (e: Exception) {
                _events.emit(friendlyError(e))
            }
        }
    }

    fun setHaptics(enabled: Boolean) {
        viewModelScope.launch { container.settings.setHaptics(enabled) }
    }

    // ---------- Sesión ----------

    private suspend fun handleFailure(e: Exception) {
        val api401 = (e as? ApiException)?.httpStatus == 401
        if (!api401) {
            _ui.value = _ui.value.copy(connectionError = true)
            _events.emit(friendlyError(e))
            return
        }
        // Sesión inválida: intentar recuperar con la clave guardada.
        val key = container.securePrefs.recoveryKey()
        if (key != null) {
            try {
                val identity = api.restoreIdentity(key)
                container.securePrefs.saveSession(identity.sessionToken)
                refresh()
                return
            } catch (_: Exception) {
                // sin remedio: volver a onboarding
            }
        }
        container.securePrefs.clear()
    }

    // ---------- Presencia (WebSocket, solo en primer plano) ----------

    fun connectWs() {
        val t = token() ?: return
        if (wsJob?.isActive == true) return
        wsJob = viewModelScope.launch {
            var backoff = 5_000L
            while (isActive && container.securePrefs.currentToken() != null) {
                wsClosed = false
                val connectedAt = System.currentTimeMillis()
                val socket = api.connectWs(
                    container.securePrefs.currentToken()!!,
                    onCount = { onlineUsers.value = it },
                    onClosed = { wsClosed = true },
                )
                while (isActive && !wsClosed) {
                    api.sendPing(socket)
                    delay(30_000)
                }
                socket.close(1000, null)
                // La conexión duró más de un minuto: era estable, reinicia el
                // retroceso para no arrastrar esperas de 60 s para siempre.
                if (System.currentTimeMillis() - connectedAt > 60_000) {
                    backoff = 5_000L
                } else {
                    backoff = (backoff * 2).coerceAtMost(60_000L)
                }
                delay(backoff)
            }
        }
    }

    fun disconnectWs() {
        wsJob?.cancel()
        wsJob = null
        wsClosed = true
    }

    override fun onCleared() {
        disconnectWs()
    }
}
