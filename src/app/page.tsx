'use client'

import { useEffect, useRef, useState, useCallback } from 'react'
import { AvailabilityGate } from '@/components/AvailabilityGate'
import { RedirectMessage } from '@/components/RedirectMessage'
import { BellNotifications, useFeedStatus } from '@/components/BellNotifications'
import { NewPostsBanner } from '@/components/NewPostsBanner'
import { SecurityClosed, isSecurityClosed } from '@/components/SecurityClosed'
import { TurnstileWidget } from '@/components/TurnstileWidget'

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
  _count?: { comments: number }
}

type Announcement = {
  id: string
  content: string
  active: boolean
  createdAt: string
} | null

type SortOption = 'newest' | 'oldest' | 'most_liked' | 'least_liked' | 'most_commented'
type FilterOption = 'all' | 'admin' | 'users'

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
  // Si esta variable de entorno está activa (solo en Vercel),
  // mostramos la pantalla de redirección en vez del contenido normal.
  // Netlify NO tiene esta variable → muestra la página normal.
  const showRedirect = process.env.NEXT_PUBLIC_SHOW_REDIRECT_MESSAGE === 'true'

  const [posts, setPosts] = useState<Post[] | null>(null)
  const [isAdmin, setIsAdmin] = useState(false)
  const [loading, setLoading] = useState(true)
  const [submitting, setSubmitting] = useState(false)
  const [announcement, setAnnouncement] = useState<Announcement>(null)

  // Filtros
  const [sort, setSort] = useState<SortOption>('newest')
  const [filter, setFilter] = useState<FilterOption>('all')
  const [search, setSearch] = useState('')
  const [searchInput, setSearchInput] = useState('')

  // Formulario de post
  const [author, setAuthor] = useState('')
  const [content, setContent] = useState('')
  const [postTurnstileToken, setPostTurnstileToken] = useState('')

  // Panel de admin
  const [adminOpen, setAdminOpen] = useState(false)
  const [adminPwd, setAdminPwd] = useState('')
  const [adminStatus, setAdminStatus] = useState('')

  // Formulario de anuncio (admin)
  const [announText, setAnnounText] = useState('')
  const [announSending, setAnnounSending] = useState(false)

  // Set de posts con comentarios abiertos
  const [openComments, setOpenComments] = useState<Set<string>>(new Set())

  // Feed status (para detectar mensajes nuevos y notificaciones)
  const { newPostsCount, markSeen } = useFeedStatus()

  // Cuando el usuario recarga la página manualmente o crea un post,
  // reseteamos el contador de mensajes nuevos
  useEffect(() => {
    markSeen()
  }, [markSeen])

  const fetchPosts = useCallback(async () => {
    try {
      const params = new URLSearchParams()
      params.set('sort', sort)
      params.set('filter', filter)
      if (search) params.set('search', search)
      const res = await fetch(`/api/posts?${params.toString()}`, { cache: 'no-store' })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error')
      setPosts(data.posts || [])
    } catch (e: any) {
      showToast(e.message || 'No se pudieron cargar las publicaciones')
      setPosts([])
    } finally {
      setLoading(false)
    }
  }, [sort, filter, search])

  const fetchAdminStatus = useCallback(async () => {
    try {
      const res = await fetch('/api/admin/me', { cache: 'no-store' })
      const data = await res.json()
      setIsAdmin(Boolean(data.isAdmin))
    } catch {
      setIsAdmin(false)
    }
  }, [])

  const fetchAnnouncement = useCallback(async () => {
    try {
      const res = await fetch('/api/announcement', { cache: 'no-store' })
      const data = await res.json()
      setAnnouncement(data.announcement || null)
    } catch {
      setAnnouncement(null)
    }
  }, [])

  useEffect(() => {
    fetchPosts()
    fetchAdminStatus()
    fetchAnnouncement()
  }, [fetchPosts, fetchAdminStatus, fetchAnnouncement])

  // Re-fetch cuando cambian los filtros
  useEffect(() => {
    fetchPosts()
  }, [fetchPosts])

  /* ---------- Acciones ---------- */
  async function handleCreatePost(e: React.FormEvent) {
    e.preventDefault()
    const c = content.trim()
    if (!c) return

    // Si Turnstile está configurado, requerir token
    if (process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !postTurnstileToken) {
      showToast('Completa la verificación anti-bot primero')
      return
    }

    setSubmitting(true)
    try {
      const res = await fetch('/api/posts', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          content: c,
          name: author.trim() || undefined,
          turnstileToken: postTurnstileToken,
        }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al publicar')
      setContent('')
      setPostTurnstileToken('') // reset token después de usarlo
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo publicar')
    } finally {
      setSubmitting(false)
    }
  }

  async function handleVote(postId: string, type: 'like' | 'dislike') {
    try {
      const res = await fetch(`/api/posts/${postId}/vote`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ type }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al votar')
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

  async function handleAddComment(postId: string, name: string, text: string, turnstileToken?: string) {
    try {
      const res = await fetch(`/api/posts/${postId}/comments`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          content: text,
          name: name.trim() || undefined,
          turnstileToken: turnstileToken || '',
        }),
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

  async function handleDeleteAllPosts() {
    if (
      !confirm(
        '¿BORRAR TODAS las publicaciones excepto las del admin y la de más likes?\n\nEsta acción NO se puede deshacer.',
      )
    ) {
      return
    }
    try {
      const res = await fetch('/api/posts/delete-all', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ confirm: 'yes' }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al borrar')
      showToast(`✅ ${data.message || 'Borrado completo'}`)
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo completar el borrado')
    }
  }

  async function handleCreateAnnouncement(e: React.FormEvent) {
    e.preventDefault()
    const text = announText.trim()
    if (!text) return
    setAnnounSending(true)
    try {
      const res = await fetch('/api/announcement', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content: text }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error al crear anuncio')
      setAnnounText('')
      await fetchAnnouncement()
      showToast('✅ Anuncio publicado')
    } catch (e: any) {
      showToast(e.message || 'No se pudo crear el anuncio')
    } finally {
      setAnnounSending(false)
    }
  }

  async function handleDeleteAnnouncement() {
    if (!confirm('¿Quitar el anuncio actual?')) return
    try {
      const res = await fetch('/api/announcement', { method: 'DELETE' })
      if (!res.ok) throw new Error('Error al borrar')
      await fetchAnnouncement()
      showToast('Anuncio eliminado')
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

  function handleSearchSubmit(e: React.FormEvent) {
    e.preventDefault()
    setSearch(searchInput.trim())
  }

  function clearSearch() {
    setSearchInput('')
    setSearch('')
  }

  async function handleShare(postId: string) {
    const url = `${window.location.origin}/post/${postId}`
    try {
      if (navigator.share) {
        // API de compartir nativa (móvil)
        await navigator.share({
          title: 'Fun Fun endb',
          text: 'Mira esta publicación en Fun Fun endb',
          url,
        })
      } else {
        // Fallback: copiar al portapapeles
        await navigator.clipboard.writeText(url)
        showToast('✅ Link copiado al portapapeles')
      }
    } catch {
      // Si el usuario cancela el diálogo de compartir, no mostramos error
      // pero sí mostramos el link copiado como fallback
      try {
        await navigator.clipboard.writeText(url)
        showToast('✅ Link copiado al portapapeles')
      } catch {
        showToast('No se pudo copiar el link')
      }
    }
  }

  /* ---------- Render ---------- */

  // CIERRE POR SEGURIDAD: tiene prioridad sobre todo lo demás.
  // Para reabrir: cambiar SECURITY_CLOSED a false en SecurityClosed.tsx
  if (isSecurityClosed()) {
    return <SecurityClosed />
  }

  // MODO REDIRECCIÓN (solo Vercel): muestra pantalla de "Upss..."
  // El contenido normal sigue disponible para Netlify.
  if (showRedirect) {
    return <RedirectMessage />
  }

  return (
    <AvailabilityGate>
      {/* Campana de notificaciones (esquina superior derecha) */}
      <BellNotifications />

      {/* Banner de mensajes nuevos (arriba al centro, solo si hay) */}
      <NewPostsBanner
        count={newPostsCount}
        onReload={() => window.location.reload()}
      />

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
            className="fun-btn fun-btn--ghost"
            type="button"
            onClick={() => setAdminOpen((v) => !v)}
          >
            {isAdmin ? 'Panel de admin' : 'Soy admin'}
          </button>
        </header>

        {/* ANUNCIO DEL ADMIN (banner grande) */}
        {announcement && (
          <div className="fun-announcement" role="status">
            <div className="fun-announcement__icon" aria-hidden="true">📢</div>
            <div className="fun-announcement__content">
              <div className="fun-announcement__label">Anuncio del admin</div>
              <p className="fun-announcement__text">{announcement.content}</p>
            </div>
            {isAdmin && (
              <button
                className="fun-announcement__close"
                type="button"
                onClick={handleDeleteAnnouncement}
                aria-label="Quitar anuncio"
              >
                ✕
              </button>
            )}
          </div>
        )}

        {/* PANEL DE ADMIN */}
        {adminOpen && (
          <section className="fun-admin-panel" aria-labelledby="adminPanelTitle">
            <h2 id="adminPanelTitle" className="fun-admin-panel__title">
              Panel del admin
            </h2>

            {!isAdmin ? (
              <div className="fun-admin-panel__row">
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
                <button className="fun-btn fun-btn--black" type="button" onClick={handleAdminLogin}>
                  Entrar
                </button>
              </div>
            ) : (
              <>
                <div className="fun-admin-panel__row">
                  <span style={{ fontWeight: 700 }}>🛡️ Sesión admin activa</span>
                  <button className="fun-btn fun-btn--ghost" type="button" onClick={handleAdminLogout}>
                    Cerrar sesión
                  </button>
                </div>

                {/* Crear anuncio */}
                <form className="fun-admin-panel__section" onSubmit={handleCreateAnnouncement}>
                  <label className="fun-admin-panel__label">📢 Crear anuncio (banner grande):</label>
                  <div className="fun-admin-panel__row">
                    <input
                      className="fun-input"
                      type="text"
                      maxLength={500}
                      placeholder="Escribe el anuncio que verán todos..."
                      value={announText}
                      onChange={(e) => setAnnounText(e.target.value)}
                      required
                    />
                    <button
                      className="fun-btn fun-btn--black"
                      type="submit"
                      disabled={announSending || !announText.trim()}
                    >
                      {announSending ? '...' : 'Publicar'}
                    </button>
                  </div>
                </form>

                {/* Borrar todas las publicaciones */}
                <div className="fun-admin-panel__section">
                  <label className="fun-admin-panel__label">⚠️ Borrado masivo:</label>
                  <div className="fun-admin-panel__row">
                    <button
                      className="fun-btn fun-btn--danger"
                      type="button"
                      onClick={handleDeleteAllPosts}
                    >
                      🗑 Borrar todas las publicaciones
                    </button>
                    <span style={{ fontSize: 12, opacity: 0.8 }}>
                      Conserva las del admin y la de más likes
                    </span>
                  </div>
                </div>
              </>
            )}

            {adminStatus && (
              <p className="fun-admin-panel__status" role="status" aria-live="polite">
                {adminStatus}
              </p>
            )}
          </section>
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
              <TurnstileWidget onToken={setPostTurnstileToken} />
              <button
                className="fun-btn fun-btn--black"
                type="submit"
                disabled={submitting || !content.trim() || (!!process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !postTurnstileToken)}
              >
                {submitting ? 'Publicando...' : 'Publicar'}
              </button>
            </form>

            {/* SISTEMA DE FILTROS */}
            <div className="fun-filters">
              <div className="fun-filters__row">
                <label className="fun-filters__label">Ordenar:</label>
                <select
                  className="fun-select"
                  value={sort}
                  onChange={(e) => setSort(e.target.value as SortOption)}
                >
                  <option value="newest">🆕 Más recientes primero</option>
                  <option value="oldest">📜 Más antiguos primero</option>
                  <option value="most_liked">🔥 Más gustados</option>
                  <option value="least_liked">👎 Menos gustados</option>
                  <option value="most_commented">💬 Más comentados</option>
                </select>
              </div>

              <div className="fun-filters__row">
                <label className="fun-filters__label">Mostrar:</label>
                <select
                  className="fun-select"
                  value={filter}
                  onChange={(e) => setFilter(e.target.value as FilterOption)}
                >
                  <option value="all">📋 Todas</option>
                  <option value="admin">🛡️ Solo admin</option>
                  <option value="users">👤 Solo usuarios</option>
                </select>
              </div>

              <form className="fun-filters__search" onSubmit={handleSearchSubmit}>
                <input
                  className="fun-input fun-filters__search-input"
                  type="text"
                  maxLength={100}
                  placeholder="🔎 Buscar en publicaciones..."
                  value={searchInput}
                  onChange={(e) => setSearchInput(e.target.value)}
                />
                <button className="fun-btn fun-btn--black fun-btn--small" type="submit">Buscar</button>
                {search && (
                  <button className="fun-btn fun-btn--ghost fun-btn--small" type="button" onClick={clearSearch}>
                    ✕ Limpiar
                  </button>
                )}
              </form>
            </div>

            {/* Estado de búsqueda activa */}
            {search && (
              <p className="fun-search-active">
                Mostrando resultados para: <strong>"{search}"</strong>
              </p>
            )}

            {/* Lista de publicaciones */}
            {loading ? (
              <div className="fun-loading">Cargando publicaciones</div>
            ) : posts && posts.length === 0 ? (
              <p className="fun-empty-state">
                {search
                  ? 'No se encontraron publicaciones con esa búsqueda.'
                  : 'No hay publicaciones todavía. ¡Sé el primero en Funar!'}
              </p>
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
                    onAddComment={(name, text, token) => handleAddComment(post.id, name, text, token)}
                    onDeletePost={() => handleDeletePost(post.id)}
                    onDeleteComment={(cid) => handleDeleteComment(post.id, cid)}
                    onShare={() => handleShare(post.id)}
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
  onShare,
}: {
  post: Post
  isAdmin: boolean
  commentsOpen: boolean
  onToggleComments: () => void
  onVote: (type: 'like' | 'dislike') => void
  onAddComment: (name: string, text: string, turnstileToken?: string) => void
  onDeletePost: () => void
  onDeleteComment: (commentId: string) => void
  onShare: () => void
}) {
  const [commentName, setCommentName] = useState('')
  const [commentText, setCommentText] = useState('')
  const [sending, setSending] = useState(false)
  const [commentTurnstileToken, setCommentTurnstileToken] = useState('')

  async function submitComment(e: React.FormEvent) {
    e.preventDefault()
    if (!commentText.trim()) return
    // Si Turnstile está configurado, requerir token
    if (process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !commentTurnstileToken) {
      showToast('Completa la verificación anti-bot primero')
      return
    }
    setSending(true)
    await onAddComment(commentName, commentText.trim(), commentTurnstileToken)
    setCommentText('')
    setCommentTurnstileToken('')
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
        <button
          type="button"
          className="fun-share-btn"
          onClick={() => onShare()}
          aria-label="Compartir publicación"
          title="Copiar link directo a este post"
        >
          📨 Compartir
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
            <TurnstileWidget onToken={setCommentTurnstileToken} />
            <button
              className="fun-btn fun-btn--black fun-btn--small"
              type="submit"
              disabled={sending || (!!process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !commentTurnstileToken)}
            >
              {sending ? 'Enviando...' : 'Comentar'}
            </button>
          </form>
        </div>
      )}
    </article>
  )
}
