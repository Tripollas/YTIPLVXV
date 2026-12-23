package com.funfun.app.data

import com.funfun.app.proto.Comment
import com.funfun.app.proto.Post

/** Modelos de UI + mapeadores desde protobuf y Room. */
data class PostUi(
    val id: String,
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

fun Post.toUi() = PostUi(
    id = id,
    authorId = authorId,
    authorName = authorName,
    content = content,
    createdAt = createdAtUnix,
    editedAt = editedAtUnix,
    upvotes = upvotes,
    downvotes = downvotes,
    commentCount = commentCount,
    myVote = myVote,
)

fun PostEntity.toUi() = PostUi(
    id = id,
    authorId = authorId,
    authorName = authorName,
    content = content,
    createdAt = createdAt,
    editedAt = editedAt,
    upvotes = upvotes,
    downvotes = downvotes,
    commentCount = commentCount,
    myVote = myVote,
)

fun PostUi.toEntity() = PostEntity(
    id = id,
    authorId = authorId,
    authorName = authorName,
    content = content,
    createdAt = createdAt,
    editedAt = editedAt,
    upvotes = upvotes,
    downvotes = downvotes,
    commentCount = commentCount,
    myVote = myVote,
)

data class CommentUi(
    val id: String,
    val postId: String,
    val parentId: String,
    val authorId: String,
    val authorName: String,
    val content: String,
    val createdAt: Long,
    val deleted: Boolean,
)

fun Comment.toUi() = CommentUi(
    id = id,
    postId = postId,
    parentId = parentId,
    authorId = authorId,
    authorName = authorName,
    content = content,
    createdAt = createdAtUnix,
    deleted = deleted,
)
