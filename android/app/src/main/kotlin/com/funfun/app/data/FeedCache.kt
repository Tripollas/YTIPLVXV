package com.funfun.app.data

import android.content.Context
import androidx.room.Dao
import androidx.room.Database
import androidx.room.Entity
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.room.Upsert
import kotlinx.coroutines.flow.Flow

/** FUN FUN v0.1 — caché local del feed para lectura sin conexión. */
@Entity(tableName = "posts")
data class PostEntity(
    @PrimaryKey val id: String,
    val authorId: String,
    val authorName: String,
    val content: String,
    val createdAt: Long,
    val editedAt: Long,
    val upvotes: Int,
    val downvotes: Int,
    val commentCount: Int,
    val myVote: Int,
)

@Dao
interface PostDao {
    @Upsert
    suspend fun upsertAll(posts: List<PostEntity>)

    @Query("SELECT * FROM posts ORDER BY createdAt DESC")
    fun observeAll(): Flow<List<PostEntity>>

    @Query("SELECT commentCount FROM posts WHERE id = :id")
    suspend fun commentCount(id: String): Int?

    @Query("UPDATE posts SET upvotes = :up, downvotes = :down, myVote = :vote WHERE id = :id")
    suspend fun updateVotes(id: String, up: Int, down: Int, vote: Int)

    @Query("UPDATE posts SET content = :content, editedAt = :editedAt WHERE id = :id")
    suspend fun updateContent(id: String, content: String, editedAt: Long)

    @Query("UPDATE posts SET commentCount = :count WHERE id = :id")
    suspend fun updateCommentCount(id: String, count: Int)

    @Query("DELETE FROM posts WHERE id = :id")
    suspend fun delete(id: String)

    @Query("DELETE FROM posts")
    suspend fun clear()
}

@Database(entities = [PostEntity::class], version = 1, exportSchema = false)
abstract class FunDatabase : RoomDatabase() {
    abstract fun postDao(): PostDao
}

class FeedCache(context: Context, passphrase: ByteArray) {
    // FUN SECURE R2 — SQLCipher: la caché local queda cifrada en disco
    // (AES-256); la frase de paso vive en EncryptedSharedPreferences.
    init {
        // sqlcipher-android se inicializa cargando la librería nativa.
        System.loadLibrary("sqlcipher")
    }

    private val db: FunDatabase = Room.databaseBuilder(
        context.applicationContext,
        FunDatabase::class.java,
        "funfun_cache.db",
    )
        .openHelperFactory(net.zetetic.database.sqlcipher.SupportOpenHelperFactory(passphrase))
        .fallbackToDestructiveMigration()
        .build()

    /** Feed cacheado (se muestra al instante, incluso sin conexión). */
    val posts: Flow<List<PostEntity>> = db.postDao().observeAll()

    suspend fun replaceAll(posts: List<PostEntity>) {
        db.postDao().clear()
        db.postDao().upsertAll(posts)
    }

    suspend fun upsert(posts: List<PostEntity>) = db.postDao().upsertAll(posts)

    suspend fun updateVotes(id: String, up: Int, down: Int, vote: Int) =
        db.postDao().updateVotes(id, up, down, vote)

    suspend fun updateContent(id: String, content: String, editedAt: Long) =
        db.postDao().updateContent(id, content, editedAt)

    suspend fun updateCommentCount(id: String, count: Int) =
        db.postDao().updateCommentCount(id, count)

    suspend fun currentCommentCount(id: String): Int? = db.postDao().commentCount(id)

    suspend fun delete(id: String) = db.postDao().delete(id)
}
