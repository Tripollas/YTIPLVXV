'use client'

import { useEffect, useState, useCallback } from 'react'
import { useParams } from 'next/navigation'
import { AvailabilityGate } from '@/components/AvailabilityGate'
import { RedirectMessage } from '@/components/RedirectMessage'
import { BellNotifications } from '@/components/BellNotifications'
import { SecurityClosed, isSecurityClosed } from '@/components/SecurityClosed'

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

export default function PostDetailPage() {
  const params = useParams<{ id: string }>()
  const postId = params.id

  // Si Vercel tiene activada la variable de redirección, mostrar el mensaje
  // en vez del contenido normal (migración a Netlify).
  const showRedirect = process.env.NEXT_PUBLIC_SHOW_REDIRECT_MESSAGE === 'true'

  const [post, setPost] = useState<Post | null>(null)
  const [loading, setLoading] = useState(true)
  const [isAdmin, setIsAdmin] = useState(false)
  const [commentName, setCommentName] = useState('')
  const [commentText, setCommentText] = useState('')
  const [sending, setSending] = useState(false)

  const fetchPost = useCallback(async () => {
    try {
      // Traemos todos los posts y buscamos el nuestro (aprovecha la API existente)
      // Para producción ideal sería un /api/posts/[id] GET, pero esto funciona.
      const res = await fetch('/api/posts', { cache: 'no-store' })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error')
      const found = (data.posts || []).find((p: Post) => p.id === postId)
      if (!found) {
        setPost(null)
        showToast('Publicación no encontrada')
      } else {
        setPost(found)
      }
    } catch (e: any) {
      showToast(e.message || 'No se pudo cargar la publicación')
    } finally {
      setLoading(false)
    }
  }, [postId])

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
    fetchPost()
    fetchAdminStatus()
  }, [fetchPost, fetchAdminStatus])

  async function handleVote(type: 'like' | 'dislike') {
    if (!post) return
    try {
      const res = await fetch(`/api/posts/${post.id}/vote`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ type }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al votar')
      setPost((prev) =>
        prev
          ? { ...prev, likes: data.likes ?? prev.likes, dislikes: data.dislikes ?? prev.dislikes }
          : prev,
      )
    } catch (e: any) {
      showToast(e.message || 'No se pudo registrar el voto')
    }
  }

  async function handleAddComment(text: string) {
    if (!post) return
    setSending(true)
    try {
      const res = await fetch(`/api/posts/${post.id}/comments`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: text, name: commentName.trim() || undefined }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al comentar')
      await fetchPost()
    } catch (e: any) {
      showToast(e.message || 'No se pudo agregar el comentario')
    } finally {
      setSending(false)
    }
  }

  async function handleDeleteComment(commentId: string) {
    if (!post) return
    if (!confirm('¿Eliminar este comentario?')) return
    try {
      const res = await fetch(`/api/posts/${post.id}/comments/${commentId}`, {
        method: 'DELETE',
      })
      if (!res.ok) throw new Error('Error al eliminar')
      await fetchPost()
    } catch (e: any) {
      showToast(e.message || 'No se pudo eliminar')
    }
  }

  async function handleCopyLink() {
    const url = window.location.href
    try {
      await navigator.clipboard.writeText(url)
      showToast('✅ Link copiado al portapapeles')
    } catch {
      // Fallback para navegadores viejos
      const ta = document.createElement('textarea')
      ta.value = url
      document.body.appendChild(ta)
      ta.select()
      document.execCommand('copy')
      document.body.removeChild(ta)
      showToast('✅ Link copiado')
    }
  }

  async function submitComment(e: React.FormEvent) {
    e.preventDefault()
    if (!commentText.trim()) return
    await handleAddComment(commentText.trim())
    setCommentText('')
  }

  /* ---------- Render ---------- */

  // CIERRE POR SEGURIDAD: tiene prioridad sobre todo.
  if (isSecurityClosed()) {
    return <SecurityClosed />
  }

  // MODO REDIRECCIÓN (solo Vercel)
  if (showRedirect) {
    return <RedirectMessage />
  }

  return (
    <AvailabilityGate>
      <BellNotifications />
      <div className="fun-body">
        {/* HERO (versión compacta para no romper el estilo) */}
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
          <h1 className="fun-hero__title" style={{ fontSize: 'clamp(28px, 7vw, 64px)' }}>
            Fun Fun <span>endb</span>
          </h1>
          <a href="/" className="fun-btn fun-btn--ghost" type="button">
            ← Volver a Funacion
          </a>
        </header>

        <main className="fun-container">
          {loading ? (
            <div className="fun-loading">Cargando publicación...</div>
          ) : !post ? (
            <p className="fun-empty-state">
              😕 Publicación no encontrada.
              <br />
              <br />
              <a href="/" className="fun-btn fun-btn--black">← Volver al inicio</a>
            </p>
          ) : (
            <>
              {/* Botón de compartir arriba */}
              <div style={{ display: 'flex', justifyContent: 'flex-end', marginBottom: 14 }}>
                <button
                  className="fun-btn fun-btn--ghost fun-btn--small"
                  type="button"
                  onClick={handleCopyLink}
                >
                  📨 Compartir este post
                </button>
              </div>

              {/* El post */}
              <article className={`fun-post${post.isAdmin ? ' fun-post--admin' : ''}`}>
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
                    onClick={() => handleVote('like')}
                  >
                    <span aria-hidden="true">👍</span>
                    <span>{post.likes}</span>
                  </button>
                  <button
                    type="button"
                    className="fun-dislike-btn"
                    aria-label="No me gusta"
                    onClick={() => handleVote('dislike')}
                  >
                    <span aria-hidden="true">👎</span>
                    <span>{post.dislikes}</span>
                  </button>
                </div>
              </article>

              {/* Sección de comentarios siempre abierta */}
              <section style={{ marginTop: 20 }}>
                <h2 className="fun-section__title" style={{ fontSize: 22, marginBottom: 12 }}>
                  💬 Comentarios ({post.comments.length})
                </h2>

                <div className="fun-comments fun-comments--open" style={{ borderRadius: 14 }}>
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
                              onClick={() => handleDeleteComment(c.id)}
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
                    <button
                      className="fun-btn fun-btn--black fun-btn--small"
                      type="submit"
                      disabled={sending}
                    >
                      {sending ? 'Enviando...' : 'Comentar'}
                    </button>
                  </form>
                </div>
              </section>

              {/* Botón de compartir abajo también */}
              <div style={{ textAlign: 'center', marginTop: 24 }}>
                <button
                  className="fun-btn fun-btn--ghost"
                  type="button"
                  onClick={handleCopyLink}
                >
                  📨 Compartir este post
                </button>
              </div>
            </>
          )}
        </main>

        <footer className="fun-footer">
          <p>© {new Date().getFullYear()} Fun Fun endb · Hecho con cariño amarillo.</p>
        </footer>
      </div>
    </AvailabilityGate>
  )
}
