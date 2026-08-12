'use client'

import { useEffect, useRef, useState, useCallback } from 'react'
import { AvailabilityGate } from '@/components/AvailabilityGate'

/* ---------- Tipos ---------- */
type Comment = {
  id: string
  postId: string
  author: string
  authorId: string
  isAdmin: boolean
  content: string
  createdAt: string
}

type Post = {
  id: string
  author: string
  authorId: string
  isAdmin: boolean
  content: string
  createdAt: string
  likes: number
  dislikes: number
  comments: Comment[]
}

type VoteState = 'like' | 'dislike' | null

/* ---------- Utilidades ---------- */
function formatDate(iso: string): string {
  try {
    const d = new Date(iso)
    return d.toLocaleDateString('es-ES', {
      day: '2-digit',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    })
  } catch {
    return ''
  }
}

function initials(name: string): string {
  const n = (name || '?').trim()
  if (!n) return '?'
  const parts = n.split(/\s+/)
  return (parts[0][0] + (parts[1]?.[0] || '')).toUpperCase()
}

function showToast(msg: string) {
  const existing = document.getElementById('fun-toast')
  if (existing) existing.remove()
  const t = document.createElement('div')
  t.id = 'fun-toast'
  t.className = 'fun-toast'
  t.textContent = msg
  document.body.appendChild(t)
  setTimeout(() => t.remove(), 3500)
}

/* ---------- Componente principal ---------- */
export default function Home() {
  const [posts, setPosts] = useState<Post[] | null>(null)
  const [isAdmin, setIsAdmin] = useState(false)
  const [loading, setLoading] = useState(true)
  const [submitting, setSubmitting] = useState(false)

  // Formulario de post
  const [author, setAuthor] = useState('')
  const [content, setContent] = useState('')

  // Panel de admin
  const [adminOpen, setAdminOpen] = useState(false)
  const [adminPwd, setAdminPwd] = useState('')
  const [adminStatus, setAdminStatus] = useState('')

  // Set de posts con comentarios abiertos
  const [openComments, setOpenComments] = useState<Set<string>>(new Set())

  const fetchPosts = useCallback(async () => {
    try {
      const res = await fetch('/api/posts', { cache: 'no-store' })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error')
      setPosts(data.posts || [])
    } catch (e: any) {
      showToast(e.message || 'No se pudieron cargar las publicaciones')
      setPosts([])
    } finally {
      setLoading(false)
    }
  }, [])

  const fetchAdminStatus = useCallback(async () => {
    try {
      const res = await fetch('/api/admin/me', { cache: 'no-store' })
      const data = await res.json()
      setIsAdmin(Boolean(data.isAdmin))
    } catch {
      setIsAdmin(false)
    }
  }, [])

  useEffect(() => {
    fetchPosts()
    fetchAdminStatus()
  }, [fetchPosts, fetchAdminStatus])

  /* ---------- Acciones ---------- */
  async function handleCreatePost(e: React.FormEvent) {
    e.preventDefault()
    const c = content.trim()
    if (!c) return
    setSubmitting(true)
    try {
      const res = await fetch('/api/posts', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: c, name: author.trim() || undefined }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al publicar')
      setContent('')
      await fetchPosts()
      // Si era anónimo, el backend le asignó un nombre; lo dejamos vacío en la UI
    } catch (e: any) {
      showToast(e.message || 'No se pudo publicar')
    } finally {
      setSubmitting(false)
    }
  }

  async function handleVote(postId: string, type: 'like' | 'dislike') {
    // Optimistic: no bloqueamos, pero recargamos el estado real tras la respuesta
    try {
      const res = await fetch(`/api/posts/${postId}/vote`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ type }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al votar')
      // Actualizar el post específico sin recargar todo
      setPosts((prev) =>
        prev
          ? prev.map((p) =>
              p.id === postId
                ? { ...p, likes: data.likes ?? p.likes, dislikes: data.dislikes ?? p.dislikes }
                : p,
            )
          : prev,
      )
    } catch (e: any) {
      showToast(e.message || 'No se pudo registrar el voto')
    }
  }

  async function handleAddComment(postId: string, name: string, text: string) {
    try {
      const res = await fetch(`/api/posts/${postId}/comments`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: text, name: name.trim() || undefined }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al comentar')
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo agregar el comentario')
    }
  }

  async function handleDeletePost(postId: string) {
    if (!confirm('¿Eliminar esta publicación? Esta acción no se puede deshacer.')) return
    try {
      const res = await fetch(`/api/posts/${postId}`, { method: 'DELETE' })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al eliminar')
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo eliminar')
    }
  }

  async function handleDeleteComment(postId: string, commentId: string) {
    if (!confirm('¿Eliminar este comentario?')) return
    try {
      const res = await fetch(`/api/posts/${postId}/comments/${commentId}`, {
        method: 'DELETE',
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al eliminar')
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo eliminar')
    }
  }

  async function handleAdminLogin() {
    if (!adminPwd) return
    try {
      const res = await fetch('/api/admin/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ password: adminPwd }),
      })
      const data = await res.json()
      if (!res.ok) {
        setAdminStatus(data?.error || 'Contraseña incorrecta')
        return
      }
      setIsAdmin(true)
      setAdminStatus('Sesión admin activa. Tus publicaciones y comentarios aparecerán primero.')
      setAdminPwd('')
      await fetchPosts()
    } catch (e: any) {
      setAdminStatus('Error al iniciar sesión')
    }
  }

  async function handleAdminLogout() {
    try {
      await fetch('/api/admin/logout', { method: 'POST' })
      setIsAdmin(false)
      setAdminStatus('Sesión cerrada.')
      await fetchPosts()
    } catch {
      setAdminStatus('Error al cerrar sesión')
    }
  }

  function toggleComments(postId: string) {
    setOpenComments((prev) => {
      const next = new Set(prev)
      if (next.has(postId)) next.delete(postId)
      else next.add(postId)
      return next
    })
  }

  /* ---------- Render ---------- */
  return (
    <AvailabilityGate>
    <div className="fun-body">
      {/* HERO / BANNER */}
      <header className="fun-hero" role="banner">
        <div className="fun-hero__smiley" aria-hidden="true">
          <svg viewBox="0 0 120 120" width="100%" height="100%" focusable="false">
            <circle cx="42" cy="46" r="10" />
            <circle cx="78" cy="46" r="10" />
            <path
              d="M32 70 Q60 100 88 70"
              fill="none"
              stroke="currentColor"
              strokeWidth="12"
              strokeLinecap="round"
            />
          </svg>
        </div>
        <h1 className="fun-hero__title">
          Fun Fun <span>endb</span>
        </h1>
        <p className="fun-hero__subtitle">
          Publica, ríete, comenta. Todo el mundo tiene algo que decir.
        </p>
        <button
          id="adminToggle"
          className="fun-btn fun-btn--ghost"
          type="button"
          onClick={() => setAdminOpen((v) => !v)}
        >
          {isAdmin ? 'Panel de admin' : 'Soy admin'}
        </button>
      </header>

      {/* PANEL DE ADMIN */}
      {adminOpen && (
        <section className="fun-admin-panel" aria-labelledby="adminPanelTitle">
          <h2 id="adminPanelTitle" className="fun-admin-panel__title">
            Panel del admin
          </h2>
          <div className="fun-admin-panel__row">
            {!isAdmin && (
              <input
                type="password"
                className="fun-input"
                placeholder="Contraseña de admin"
                autoComplete="current-password"
                value={adminPwd}
                onChange={(e) => setAdminPwd(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') handleAdminLogin()
                }}
              />
            )}
            {!isAdmin ? (
              <button className="fun-btn fun-btn--black" type="button" onClick={handleAdminLogin}>
                Entrar
              </button>
            ) : (
              <button className="fun-btn fun-btn--ghost" type="button" onClick={handleAdminLogout}>
                Cerrar sesión
              </button>
            )}
          </div>
          {adminStatus && (
            <p className="fun-admin-panel__status" role="status" aria-live="polite">
              {adminStatus}
            </p>
          )}
        </section>
      )}

      {/* Banner de admin activo */}
      {isAdmin && !adminOpen && (
        <div className="fun-admin-banner" role="status">
          🛡️ Sesión admin activa — tus publicaciones y comentarios aparecen primero
        </div>
      )}

      <main className="fun-container">
        <section className="fun-section" aria-labelledby="funacionTitle">
          <div className="fun-section__header">
            <h2 id="funacionTitle" className="fun-section__title">
              Funacion
            </h2>
            <span className="fun-section__count">
              {posts ? `${posts.length} ${posts.length === 1 ? 'publicación' : 'publicaciones'}` : '...'}
            </span>
          </div>

          {/* Formulario */}
          <form className="fun-post-form" aria-label="Crear nueva publicación" onSubmit={handleCreatePost}>
            <input
              className="fun-input"
              type="text"
              maxLength={40}
              placeholder="Tu nombre (opcional — si lo dejas vacío, te pondremos uno anónimo)"
              value={author}
              onChange={(e) => setAuthor(e.target.value)}
            />
            <textarea
              className="fun-input fun-input--textarea"
              rows={2}
              maxLength={280}
              placeholder="¿Qué quieres contar?"
              value={content}
              onChange={(e) => setContent(e.target.value)}
              required
            />
            <button className="fun-btn fun-btn--black" type="submit" disabled={submitting || !content.trim()}>
              {submitting ? 'Publicando...' : 'Publicar'}
            </button>
          </form>

          {/* Lista de publicaciones */}
          {loading ? (
            <div className="fun-loading">Cargando publicaciones</div>
          ) : posts && posts.length === 0 ? (
            <p className="fun-empty-state">No hay publicaciones todavía. ¡Sé el primero en Funar!</p>
          ) : (
            <div className="fun-post-list" aria-live="polite">
              {posts?.map((post) => (
                <PostCard
                  key={post.id}
                  post={post}
                  isAdmin={isAdmin}
                  commentsOpen={openComments.has(post.id)}
                  onToggleComments={() => toggleComments(post.id)}
                  onVote={(type) => handleVote(post.id, type)}
                  onAddComment={(name, text) => handleAddComment(post.id, name, text)}
                  onDeletePost={() => handleDeletePost(post.id)}
                  onDeleteComment={(cid) => handleDeleteComment(post.id, cid)}
                />
              ))}
            </div>
          )}
        </section>
      </main>

      <footer className="fun-footer">
        <p>© {new Date().getFullYear()} Fun Fun endb · Hecho con cariño amarillo.</p>
      </footer>
    </div>
    </AvailabilityGate>
  )
}

/* ---------- Tarjeta de publicación ---------- */
function PostCard({
  post,
  isAdmin,
  commentsOpen,
  onToggleComments,
  onVote,
  onAddComment,
  onDeletePost,
  onDeleteComment,
}: {
  post: Post
  isAdmin: boolean
  commentsOpen: boolean
  onToggleComments: () => void
  onVote: (type: 'like' | 'dislike') => void
  onAddComment: (name: string, text: string) => void
  onDeletePost: () => void
  onDeleteComment: (commentId: string) => void
}) {
  const [commentName, setCommentName] = useState('')
  const [commentText, setCommentText] = useState('')
  const [sending, setSending] = useState(false)

  async function submitComment(e: React.FormEvent) {
    e.preventDefault()
    if (!commentText.trim()) return
    setSending(true)
    await onAddComment(commentName, commentText.trim())
    setCommentText('')
    setSending(false)
  }

  return (
    <article className={`fun-post${post.isAdmin ? ' fun-post--admin' : ''}`} data-id={post.id}>
      <header className="fun-post__head">
        <div className="fun-post__avatar" aria-hidden="true">
          {initials(post.author)}
        </div>
        <span className="fun-post__author">{post.author}</span>
        {post.isAdmin && <span className="fun-post__badge">ADMIN</span>}
        <time className="fun-post__date" dateTime={post.createdAt}>
          {formatDate(post.createdAt)}
        </time>
      </header>

      <div className="fun-post__body">{post.content}</div>

      <div className="fun-post__actions">
        <button
          type="button"
          className="fun-like-btn"
          aria-label="Me gusta"
          onClick={() => onVote('like')}
        >
          <span aria-hidden="true">👍</span>
          <span>{post.likes}</span>
        </button>
        <button
          type="button"
          className="fun-dislike-btn"
          aria-label="No me gusta"
          onClick={() => onVote('dislike')}
        >
          <span aria-hidden="true">👎</span>
          <span>{post.dislikes}</span>
        </button>
        <button
          type="button"
          className="fun-comment-toggle"
          onClick={onToggleComments}
          aria-expanded={commentsOpen}
        >
          💬 {post.comments.length} comentario{post.comments.length === 1 ? '' : 's'}
        </button>
        {isAdmin && (
          <button
            type="button"
            className="fun-post__delete"
            onClick={onDeletePost}
            aria-label="Eliminar publicación"
          >
            🗑 Borrar
          </button>
        )}
      </div>

      {commentsOpen && (
        <div className="fun-comments fun-comments--open">
          <div className="fun-comments__list">
            {post.comments.length === 0 ? (
              <p style={{ fontSize: 13, color: '#555', margin: 0 }}>
                Aún no hay comentarios. ¡Sé el primero!
              </p>
            ) : (
              post.comments.map((c) => (
                <article
                  key={c.id}
                  className="fun-comment"
                  data-admin={c.isAdmin ? 'true' : 'false'}
                >
                  <header className="fun-comment__head">
                    <span className="fun-comment__author">{c.author}</span>
                    {c.isAdmin && <span className="fun-comment__badge">ADMIN</span>}
                    <time className="fun-comment__date" dateTime={c.createdAt}>
                      {formatDate(c.createdAt)}
                    </time>
                  </header>
                  <p className="fun-comment__text">{c.content}</p>
                  {isAdmin && (
                    <button
                      type="button"
                      className="fun-comment__delete"
                      onClick={() => onDeleteComment(c.id)}
                      aria-label="Eliminar comentario"
                    >
                      ✕
                    </button>
                  )}
                </article>
              ))
            )}
          </div>

          <form className="fun-comments__form" onSubmit={submitComment}>
            <input
              className="fun-input"
              type="text"
              maxLength={40}
              placeholder="Tu nombre (opcional)"
              value={isAdmin ? 'Admin' : commentName}
              onChange={(e) => setCommentName(e.target.value)}
              readOnly={isAdmin}
            />
            <textarea
              className="fun-input fun-input--textarea"
              rows={2}
              maxLength={280}
              placeholder="Escribe un comentario..."
              value={commentText}
              onChange={(e) => setCommentText(e.target.value)}
              required
            />
            <button className="fun-btn fun-btn--black fun-btn--small" type="submit" disabled={sending}>
              {sending ? 'Enviando...' : 'Comentar'}
            </button>
          </form>
        </div>
      )}
    </article>
  )
}
