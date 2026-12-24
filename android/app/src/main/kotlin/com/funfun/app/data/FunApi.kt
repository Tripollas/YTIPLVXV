package com.funfun.app.data

import com.funfun.app.BuildConfig
import com.funfun.app.proto.BlockRequest
import com.funfun.app.proto.Comment
import com.funfun.app.proto.CreateCommentRequest
import com.funfun.app.proto.CreateIdentityRequest
import com.funfun.app.proto.CreatePostRequest
import com.funfun.app.proto.EditPostRequest
import com.funfun.app.proto.IdentityResponse
import com.funfun.app.proto.ListBlocksResponse
import com.funfun.app.proto.ListCommentsRequest
import com.funfun.app.proto.ListCommentsResponse
import com.funfun.app.proto.ListPostsResponse
import com.funfun.app.proto.Post
import com.funfun.app.proto.PresenceResponse
import com.funfun.app.proto.ReportRequest
import com.funfun.app.proto.RestoreIdentityRequest
import com.funfun.app.proto.RotateSessionRequest
import com.funfun.app.proto.SessionResponse
import com.funfun.app.proto.TargetType
import com.funfun.app.proto.UpdateNameRequest
import com.funfun.app.proto.User
import com.funfun.app.proto.VoteRequest
import com.funfun.app.proto.PowChallengeResponse
import com.funfun.app.proto.WsClientFrame
import com.funfun.app.proto.WsServerFrame
import com.funfun.app.util.EnvCheck
import okhttp3.CertificatePinner
import okhttp3.ConnectionSpec
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.TlsVersion
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString
import org.json.JSONObject
import java.io.IOException
import java.util.concurrent.TimeUnit

/** Error de la API con el código lógico del servidor (p. ej. rate_limited). */
class ApiException(val code: String, val httpStatus: Int, detail: String) :
    IOException(detail) {
    // Throwable.message es String?: se redeclara no nula para los mensajes amables.
    override val message: String = detail
}

/**
 * Cliente de FUN FUN: Protocol Buffers binario sobre HTTPS.
 * El formato binario NO es cifrado: la seguridad del transporte la aporta TLS.
 */
class FunApi {

    /** Proveedor del id de dispositivo (lo inyecta AppContainer con SecurePrefs). */
    @Volatile
    var deviceProvider: (() -> String)? = null

    private val protobuf = "application/x-protobuf".toMediaType()

    // FUN SECURE R2 — TLS 1.3 exclusivo: versiones viejas del protocolo fuera.
    private val tls13 = ConnectionSpec.Builder(ConnectionSpec.RESTRICTED_TLS)
        .tlsVersions(TlsVersion.TLS_1_3)
        .build()

    // FUN SECURE R2 — certificate pinning: la app solo acepta la cadena real
    // del servidor (leaf actual, intermedio GTS WE1 y raíz GTS Root R4).
    // Con la raíz e intermedio pineados, la renovación del leaf no rompe la
    // app; si Render cambiara de autoridad, hay que publicar pines nuevos
    // (procedimiento en docs/SECURITY.md).
    private val pinner = CertificatePinner.Builder()
        .add(
            "ytiplvxv.onrender.com",
            "sha256/QPI0fij4f9IFNgdTG+qw55e/WWB5PK5Ev5MO8QB3PAg=",
            "sha256/kIdp6NNEd8wsugYyyIYFsi1ylMCED3hZbSR8ZFsa/A4=",
            "sha256/mEflZT5enoR1FuXLgYYGqnVEoZvmf9c2bVBpiOjYQ0c=",
        )
        .build()

    private val client = OkHttpClient.Builder()
        .connectTimeout(15, TimeUnit.SECONDS)
        .readTimeout(20, TimeUnit.SECONDS)
        .writeTimeout(20, TimeUnit.SECONDS)
        .connectionSpecs(listOf(tls13))
        .certificatePinner(pinner)
        .build()

    /**
     * Base del servidor. En debug usa la URL local de desarrollo; en release
     * se reconstruye desde fragmentos codificados ([Endpoint]) para que la
     * dirección no viaje como texto plano dentro del APK.
     */
    private fun baseUrl(): String =
        if (BuildConfig.DEBUG) BuildConfig.API_BASE_URL.trimEnd('/')
        else Endpoint.base()

    private fun request(
        method: String,
        path: String,
        body: ByteArray? = null,
        token: String? = null,
    ): Request {
        val builder = Request.Builder()
            .url(baseUrl() + path)
            .header("X-Fun-Protocol", BuildConfig.PROTOCOL_VERSION.toString())
        token?.let { builder.header("Authorization", "Bearer $it") }
        // Vinculación sesión↔dispositivo: el id propio y estable por instalación.
        deviceProvider?.let { builder.header("X-Fun-Device", it()) }
        // Señal suave de entorno manipulado (root/emulador/Frida): el servidor
        // decide qué hacer con ella; la app nunca bloquea por sí sola.
        if (EnvCheck.isRisky()) builder.header("X-Fun-Env-Risky", "1")
        val payload = (body ?: ByteArray(0)).toRequestBody(protobuf)
        when (method) {
            "POST" -> builder.post(payload)
            "PATCH" -> builder.patch(payload)
            "DELETE" -> builder.delete()
            else -> builder.get()
        }
        return builder.build()
    }

    private suspend fun <T> execute(request: Request, parser: (ByteArray) -> T): T =
        kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
            client.newCall(request).execute().use { response ->
                val body = response.body ?: throw errorFrom(response)
                if (!response.isSuccessful) throw errorFrom(response)
                parser(body.bytes())
            }
        }

    private fun errorFrom(response: Response): ApiException {
        val body = runCatching { response.body?.string() }.getOrNull().orEmpty()
        val code = runCatching { JSONObject(body).getString("code") }.getOrDefault("internal")
        val message = runCatching { JSONObject(body).getString("message") }
            .getOrDefault("No se pudo completar la operación")
        return ApiException(code, response.code, message)
    }

    // ---------- FUN IDENTITY R1 ----------

    suspend fun createIdentity(): IdentityResponse =
        execute(
            request("POST", "/v1/identity", CreateIdentityRequest.newBuilder().build().toByteArray()),
        ) { IdentityResponse.parseFrom(it) }

    suspend fun restoreIdentity(recoveryKey: String): IdentityResponse =
        execute(
            request(
                "POST",
                "/v1/identity/restore",
                RestoreIdentityRequest.newBuilder().setRecoveryKey(recoveryKey).build().toByteArray(),
            ),
        ) { IdentityResponse.parseFrom(it) }

    suspend fun setName(token: String, displayName: String): User =
        execute(
            request(
                "POST",
                "/v1/identity/name",
                UpdateNameRequest.newBuilder().setDisplayName(displayName).build().toByteArray(),
                token,
            ),
        ) { User.parseFrom(it) }

    suspend fun rotateSession(token: String): SessionResponse =
        execute(
            request(
                "POST",
                "/v1/session/rotate",
                RotateSessionRequest.newBuilder().build().toByteArray(),
                token,
            ),
        ) { SessionResponse.parseFrom(it) }

    // ---------- FUNACIÓN R1 ----------

    suspend fun listPosts(token: String, cursor: String?, limit: Int): ListPostsResponse {
        val query = buildString {
            append("/v1/posts?limit=").append(limit)
            if (!cursor.isNullOrBlank()) append("&cursor=").append(java.net.URLEncoder.encode(cursor, "UTF-8"))
        }
        return execute(request("GET", query, token = token)) { ListPostsResponse.parseFrom(it) }
    }

    suspend fun createPost(
        token: String,
        content: String,
        idempotencyKey: String,
        powChallengeId: String = "",
        powNonce: Long = 0L,
    ): Post =
        execute(
            request(
                "POST",
                "/v1/posts",
                CreatePostRequest.newBuilder()
                    .setContent(content)
                    .setIdempotencyKey(idempotencyKey)
                    .setPowChallengeId(powChallengeId)
                    .setPowNonce(powNonce)
                    .build().toByteArray(),
                token,
            ),
        ) { Post.parseFrom(it) }

    // ---------- Anti-spam (PoW) ----------

    /** Pide un desafío de prueba de trabajo para poder publicar. */
    suspend fun getPowChallenge(token: String): PowChallengeResponse =
        execute(request("GET", "/v1/pow/challenge", token = token)) {
            PowChallengeResponse.parseFrom(it)
        }

    suspend fun editPost(token: String, postId: String, content: String): Post =
        execute(
            request(
                "PATCH",
                "/v1/posts/$postId",
                EditPostRequest.newBuilder().setPostId(postId).setContent(content).build().toByteArray(),
                token,
            ),
        ) { Post.parseFrom(it) }

    suspend fun deletePost(token: String, postId: String) =
        execute(request("DELETE", "/v1/posts/$postId", token = token)) {
            com.funfun.app.proto.Empty.parseFrom(it)
        }

    // ---------- FUN VOTE R1 ----------

    suspend fun vote(token: String, postId: String, value: Int): Post =
        execute(
            request(
                "POST",
                "/v1/votes",
                VoteRequest.newBuilder().setPostId(postId).setValue(value).build().toByteArray(),
                token,
            ),
        ) { Post.parseFrom(it) }

    // ---------- FUN COMMENTS R1 ----------

    suspend fun listComments(token: String, postId: String, cursor: String?, limit: Int): ListCommentsResponse {
        val query = buildString {
            append("/v1/posts/").append(postId).append("/comments?limit=").append(limit)
            if (!cursor.isNullOrBlank()) append("&cursor=").append(java.net.URLEncoder.encode(cursor, "UTF-8"))
        }
        return execute(request("GET", query, token = token)) { ListCommentsResponse.parseFrom(it) }
    }

    suspend fun createComment(
        token: String,
        postId: String,
        parentId: String?,
        content: String,
        idempotencyKey: String,
    ): Comment = execute(
        request(
            "POST",
            "/v1/posts/$postId/comments",
            CreateCommentRequest.newBuilder()
                .setPostId(postId)
                .setParentId(parentId ?: "")
                .setContent(content)
                .setIdempotencyKey(idempotencyKey)
                .build().toByteArray(),
            token,
        ),
    ) { Comment.parseFrom(it) }

    suspend fun deleteComment(token: String, commentId: String) =
        execute(request("DELETE", "/v1/comments/$commentId", token = token)) {
            com.funfun.app.proto.Empty.parseFrom(it)
        }

    // ---------- FUN GUARD R1 ----------

    suspend fun report(token: String, targetType: TargetType, targetId: String, reason: Int) =
        execute(
            request(
                "POST",
                "/v1/reports",
                ReportRequest.newBuilder()
                    .setTargetType(targetType)
                    .setTargetId(targetId)
                    .setReason(reason)
                    .build().toByteArray(),
                token,
            ),
        ) { com.funfun.app.proto.Empty.parseFrom(it) }

    suspend fun block(token: String, userId: String) =
        execute(
            request(
                "POST",
                "/v1/blocks",
                BlockRequest.newBuilder().setUserId(userId).build().toByteArray(),
                token,
            ),
        ) { com.funfun.app.proto.Empty.parseFrom(it) }

    suspend fun unblock(token: String, userId: String) =
        execute(request("DELETE", "/v1/blocks/$userId", token = token)) {
            com.funfun.app.proto.Empty.parseFrom(it)
        }

    suspend fun listBlocks(token: String): ListBlocksResponse =
        execute(request("GET", "/v1/blocks", token = token)) { ListBlocksResponse.parseFrom(it) }

    // ---------- Presencia ----------

    suspend fun presence(): Int =
        execute(request("GET", "/v1/presence")) { PresenceResponse.parseFrom(it).onlineUsers }

    // ---------- Tiempo real (WebSocket) ----------

    /**
     * Conecta al canal de presencia. Envía el token como primer frame.
     * El contador de conectados llega por [onCount]; la desconexión por [onClosed].
     */
    fun connectWs(token: String, onCount: (Int) -> Unit, onClosed: () -> Unit): WebSocket {
        val url = baseUrl().replaceFirst("http", "ws") + "/v1/ws"
        val wsRequest = Request.Builder()
            .url(url)
            .header("X-Fun-Protocol", BuildConfig.PROTOCOL_VERSION.toString())
        deviceProvider?.let { wsRequest.header("X-Fun-Device", it()) }
        return client.newWebSocket(
            wsRequest.build(),
            object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) {
                    val auth = WsClientFrame.newBuilder().setAuthToken(token).build()
                    webSocket.send(auth.toByteArray().toByteString())
                }

                override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                    runCatching { WsServerFrame.parseFrom(bytes.toByteArray()) }
                        .getOrNull()
                        ?.let { frame ->
                            if (frame.frameCase == WsServerFrame.FrameCase.ONLINE_USERS) {
                                onCount(frame.onlineUsers)
                            }
                        }
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) =
                    onClosed()

                override fun onClosed(webSocket: WebSocket, code: Int, reason: String) =
                    onClosed()
            },
        )
    }

    /** Envía un frame de ping (heartbeat que también refresca la presencia). */
    fun sendPing(webSocket: WebSocket): Boolean {
        val ping = WsClientFrame.newBuilder().setPing(true).build()
        return webSocket.send(ping.toByteArray().toByteString())
    }
}
