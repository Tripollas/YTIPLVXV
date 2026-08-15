'use client'

import { useEffect, useState, useCallback } from 'react'
import { RulesModal } from '@/components/RulesModal'
import { BellNotifications, useFeedStatus } from '@/components/BellNotifications'
import { NewPostsBanner } from '@/components/NewPostsBanner'
import { TurnstileWidget } from '@/components/TurnstileWidget'
import { SecurityClosed, isSecurityClosed } from '@/components/SecurityClosed'
import { getCategoryInfo } from '@/lib/ai-moderation'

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
  category: string
  status: string
  modReason?: string | null
  createdAt: string
  likes: number
  dislikes: number
  comments: Comment[]
  reportCount?: number
}

type Announcement = {
  id: string
  content: string
  active: boolean
  createdAt: string
} | null

type SortOption = 'newest' | 'oldest' | 'most_liked' | 'least_liked' | 'most_commented'
type FilterOption = 'all' | 'achievement' | 'event' | 'gratitude' | 'tip' | 'poll' | 'casual'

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
  // Cierre por seguridad (mantener mientras dure la transición)
  const showSecurityClosed = isSecurityClosed()

  const [posts, setPosts] = useState<Post[] | null>(null)
  const [isAdmin, setIsAdmin] = useState(false)
  const [loading, setLoading] = useState(true)
  const [submitting, setSubmitting] = useState(false)
  const [announcement, setAnnouncement] = useState<Announcement>(null)

  // Panel admin con moderación
  const [pendingPosts, setPendingPosts] = useState<Post[]>([])
  const [reportedPosts, setReportedPosts] = useState<Post[]>([])

  const [sort, setSort] = useState<SortOption>('newest')
  const [filter, setFilter] = useState<FilterOption>('all')
  const [search, setSearch] = useState('')
  const [searchInput, setSearchInput] = useState('')

  const [author, setAuthor] = useState('')
  const [content, setContent] = useState('')
  const [postTurnstileToken, setPostTurnstileToken] = useState('')
  const [moderating, setModerating] = useState(false)

  const [adminOpen, setAdminOpen] = useState(false)
  const [adminPwd, setAdminPwd] = useState('')
  const [adminStatus, setAdminStatus] = useState('')

  const [announText, setAnnounText] = useState('')
  const [announSending, setAnnounSending] = useState(false)

  const [openComments, setOpenComments] = useState<Set<string>>(new Set())

  const { newPostsCount, markSeen } = useFeedStatus()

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

  const fetchPending = useCallback(async () => {
    if (!isAdmin) return
    try {
      const res = await fetch('/api/posts?status=pending', { cache: 'no-store' })
      const data = await res.json()
      if (res.ok) setPendingPosts(data.posts || [])
    } catch {}
  }, [isAdmin])

  useEffect(() => {
    fetchPosts()
    fetchAdminStatus()
    fetchAnnouncement()
  }, [fetchPosts, fetchAdminStatus, fetchAnnouncement])

  useEffect(() => {
    fetchPosts()
  }, [fetchPosts])

  useEffect(() => {
    if (isAdmin && adminOpen) fetchPending()
  }, [isAdmin, adminOpen, fetchPending])

  /* ---------- Acciones ---------- */
  async function handleCreatePost(e: React.FormEvent) {
    e.preventDefault()
    const c = content.trim()
    if (!c) return

    if (process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !postTurnstileToken) {
      showToast('Completa la verificación anti-bot primero')
      return
    }

    setSubmitting(true)
    setModerating(true)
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

      if (data.moderation === 'approved') {
        showToast('✅ Publicado')
      } else if (data.moderation === 'pending') {
        showToast('⏳ Tu publicación está siendo revisada por el admin')
      } else if (data.moderation === 'rejected') {
        showToast('🚫 No se pudo publicar: revisa las reglas')
      }

      setContent('')
      setPostTurnstileToken('')
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo publicar')
    } finally {
      setSubmitting(false)
      setModerating(false)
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
    if (!confirm('¿Eliminar esta publicación?')) return
    try {
      const res = await fetch(`/api/posts/${postId}`, { method: 'DELETE' })
      if (!res.ok) throw new Error('Error')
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
      if (!res.ok) throw new Error('Error')
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo eliminar')
    }
  }

  async function handleReport(postId: string) {
    const reason = prompt('¿Por qué reportas? (bullying, sexual, hate, threat, otro)')
    if (!reason) return
    try {
      const res = await fetch(`/api/posts/${postId}/report`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ reason: reason.trim() }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error')
      showToast('✅ Reporte enviado. El admin lo revisará.')
    } catch (e: any) {
      showToast(e.message || 'No se pudo reportar')
    }
  }

  async function handleApprovePost(postId: string) {
    try {
      const res = await fetch(`/api/posts/${postId}/moderate`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ action: 'approve' }),
      })
      if (!res.ok) throw new Error('Error')
      showToast('✅ Aprobado')
      await fetchPending()
      await fetchPosts()
    } catch {
      showToast('No se pudo aprobar')
    }
  }

  async function handleRejectPost(postId: string) {
    try {
      const res = await fetch(`/api/posts/${postId}/moderate`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ action: 'reject' }),
      })
      if (!res.ok) throw new Error('Error')
      showToast('🚫 Rechazado')
      await fetchPending()
      await fetchPosts()
    } catch {
      showToast('No se pudo rechazar')
    }
  }

  async function handleDeleteAllPosts() {
    if (!confirm('¿BORRAR TODAS las publicaciones excepto las del admin?')) return
    try {
      const res = await fetch('/api/posts/delete-all', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ confirm: 'yes' }),
      })
      const data = await res.json()
      if (!res.ok) throw new Error(data?.error || 'Error')
      showToast(`✅ ${data.message || 'Borrado'}`)
      await fetchPosts()
    } catch (e: any) {
      showToast(e.message || 'No se pudo borrar')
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
      if (!res.ok) throw new Error('Error')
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
    if (!confirm('¿Quitar el anuncio?')) return
    try {
      await fetch('/api/announcement', { method: 'DELETE' })
      await fetchAnnouncement()
      showToast('Anuncio eliminado')
    } catch {
      showToast('No se pudo eliminar')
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
      setAdminStatus('Sesión admin activa')
      setAdminPwd('')
      await fetchPosts()
    } catch {
      setAdminStatus('Error')
    }
  }

  async function handleAdminLogout() {
    try {
      await fetch('/api/admin/logout', { method: 'POST' })
      setIsAdmin(false)
      setAdminStatus('Sesión cerrada')
      await fetchPosts()
    } catch {}
  }

  function toggleComments(postId: string) {
    setOpenComments((prev) => {
      const next = new Set(prev)
      if (next.has(postId)) next.delete(postId)
      else next.add(postId)
      return next
    })
  }

  async function handleShare(postId: string) {
    const url = `${window.location.origin}/post/${postId}`
    try {
      if (navigator.share) {
        await navigator.share({ title: 'Foco ENB', url })
      } else {
        await navigator.clipboard.writeText(url)
        showToast('✅ Link copiado')
      }
    } catch {
      try {
        await navigator.clipboard.writeText(url)
        showToast('✅ Link copiado')
      } catch {
        showToast('No se pudo copiar')
      }
    }
  }

  /* ---------- Render ---------- */
  if (showSecurityClosed) {
    return <SecurityClosed />
  }

  return (
    <RulesModal>
      <BellNotifications />
      <NewPostsBanner count={newPostsCount} onReload={() => window.location.reload()} />

      <div className="fun-body">
        {/* HERO */}
        <header className="fun-hero" role="banner">
          <div className="fun-hero__smiley" aria-hidden="true">
            <img src="/logo.png" alt="Foco ENB" style={{ width: '100%', height: '100%', objectFit: 'contain' }} />
          </div>
          <h1 className="fun-hero__title">
            Foco <span>ENB</span>
          </h1>
          <p className="fun-hero__subtitle">
            Tu colegio, tu voz, sin hate. Comparte logros, eventos y cosas positivas.
          </p>
          <button
            className="fun-btn fun-btn--ghost"
            type="button"
            onClick={() => setAdminOpen((v) => !v)}
          >
            {isAdmin ? 'Panel de admin' : 'Soy admin'}
          </button>
        </header>

        {/* ANUNCIO */}
        {announcement && (
          <div className="fun-announcement" role="status">
            <div className="fun-announcement__icon" aria-hidden="true">📢</div>
            <div className="fun-announcement__content">
              <div className="fun-announcement__label">Anuncio</div>
              <p className="fun-announcement__text">{announcement.content}</p>
            </div>
            {isAdmin && (
              <button
                className="fun-announcement__close"
                type="button"
                onClick={handleDeleteAnnouncement}
                aria-label="Quitar anuncio"
              >✕</button>
            )}
          </div>
        )}

        {/* PANEL ADMIN */}
        {adminOpen && (
          <section className="fun-admin-panel" aria-labelledby="adminPanelTitle">
            <h2 id="adminPanelTitle" className="fun-admin-panel__title">Panel de admin</h2>

            {!isAdmin ? (
              <div className="fun-admin-panel__row">
                <input
                  type="password"
                  className="fun-input"
                  placeholder="Contraseña"
                  value={adminPwd}
                  onChange={(e) => setAdminPwd(e.target.value)}
                  onKeyDown={(e) => e.key === 'Enter' && handleAdminLogin()}
                />
                <button className="fun-btn fun-btn--black" type="button" onClick={handleAdminLogin}>Entrar</button>
              </div>
            ) : (
              <>
                <div className="fun-admin-panel__row">
                  <span style={{ fontWeight: 700 }}>🛡️ Sesión admin activa</span>
                  <button className="fun-btn fun-btn--ghost" type="button" onClick={handleAdminLogout}>Salir</button>
                </div>

                {/* Bandeja de moderación */}
                {pendingPosts.length > 0 && (
                  <div className="fun-admin-panel__section">
                    <label className="fun-admin-panel__label">
                      ⏳ Pendientes de revisión ({pendingPosts.length}):
                    </label>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: 8, marginTop: 8 }}>
                      {pendingPosts.map((p) => (
                        <div key={p.id} style={{ background: '#fffde7', padding: 8, borderRadius: 6, border: '2px solid #f59e0b' }}>
                          <div style={{ fontSize: 12, fontWeight: 700 }}>{p.author}</div>
                          <div style={{ fontSize: 13, margin: '4px 0' }}>{p.content}</div>
                          <div style={{ display: 'flex', gap: 6 }}>
                            <button
                              className="fun-btn fun-btn--black fun-btn--small"
                              type="button"
                              onClick={() => handleApprovePost(p.id)}
                            >✓ Aprobar</button>
                            <button
                              className="fun-btn fun-btn--danger fun-btn--small"
                              type="button"
                              onClick={() => handleRejectPost(p.id)}
                            >✕ Rechazar</button>
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {/* Crear anuncio */}
                <form className="fun-admin-panel__section" onSubmit={handleCreateAnnouncement}>
                  <label className="fun-admin-panel__label">📢 Crear anuncio:</label>
                  <div className="fun-admin-panel__row">
                    <input
                      className="fun-input"
                      type="text"
                      maxLength={500}
                      placeholder="Escribe el anuncio..."
                      value={announText}
                      onChange={(e) => setAnnounText(e.target.value)}
                      required
                    />
                    <button
                      className="fun-btn fun-btn--black"
                      type="submit"
                      disabled={announSending || !announText.trim()}
                    >{announSending ? '...' : 'Publicar'}</button>
                  </div>
                </form>

                {/* Borrado masivo */}
                <div className="fun-admin-panel__section">
                  <label className="fun-admin-panel__label">⚠️ Borrado masivo:</label>
                  <div className="fun-admin-panel__row">
                    <button
                      className="fun-btn fun-btn--danger"
                      type="button"
                      onClick={handleDeleteAllPosts}
                    >🗑 Borrar todas las publicaciones</button>
                  </div>
                </div>
              </>
            )}

            {adminStatus && (
              <p className="fun-admin-panel__status" role="status">{adminStatus}</p>
            )}
          </section>
        )}

        <main className="fun-container">
          <section className="fun-section" aria-labelledby="funacionTitle">
            <div className="fun-section__header">
              <h2 id="funacionTitle" className="fun-section__title">Publicaciones</h2>
              <span className="fun-section__count">
                {posts ? `${posts.length} ${posts.length === 1 ? 'post' : 'posts'}` : '...'}
              </span>
            </div>

            {/* Formulario */}
            <form className="fun-post-form" onSubmit={handleCreatePost}>
              <input
                className="fun-input"
                type="text"
                maxLength={40}
                placeholder="Tu nombre (opcional — si lo dejas vacío, te ponemos uno anónimo)"
                value={author}
                onChange={(e) => setAuthor(e.target.value)}
              />
              <textarea
                className="fun-input fun-input--textarea"
                rows={2}
                maxLength={280}
                placeholder="¿Qué quieres compartir? (logros, eventos, agradecimientos, tips...)"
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
                {moderating ? '🤖 Revisando con IA...' : submitting ? 'Publicando...' : 'Publicar'}
              </button>
              <p style={{ fontSize: 11, color: '#666', margin: '4px 0 0', textAlign: 'center' }}>
                🤖 Tu post pasa por moderación automática con IA antes de publicarse
              </p>
            </form>

            {/* Filtros */}
            <div className="fun-filters">
              <div className="fun-filters__row">
                <label className="fun-filters__label">Ordenar:</label>
                <select
                  className="fun-select"
                  value={sort}
                  onChange={(e) => setSort(e.target.value as SortOption)}
                >
                  <option value="newest">🆕 Más recientes</option>
                  <option value="oldest">📜 Más antiguos</option>
                  <option value="most_liked">🔥 Más gustados</option>
                  <option value="least_liked">👎 Menos gustados</option>
                  <option value="most_commented">💬 Más comentados</option>
                </select>
              </div>

              <div className="fun-filters__row">
                <label className="fun-filters__label">Categoría:</label>
                <select
                  className="fun-select"
                  value={filter}
                  onChange={(e) => setFilter(e.target.value as FilterOption)}
                >
                  <option value="all">📋 Todas</option>
                  <option value="achievement">🏆 Logros</option>
                  <option value="event">📅 Eventos</option>
                  <option value="gratitude">🙏 Agradecimientos</option>
                  <option value="tip">💡 Tips</option>
                  <option value="poll">🗳️ Encuestas</option>
                  <option value="casual">💬 Casual</option>
                </select>
              </div>

              <form
                className="fun-filters__search"
                onSubmit={(e) => {
                  e.preventDefault()
                  setSearch(searchInput.trim())
                }}
              >
                <input
                  className="fun-input fun-filters__search-input"
                  type="text"
                  maxLength={100}
                  placeholder="🔎 Buscar..."
                  value={searchInput}
                  onChange={(e) => setSearchInput(e.target.value)}
                />
                <button className="fun-btn fun-btn--black fun-btn--small" type="submit">Buscar</button>
                {search && (
                  <button
                    className="fun-btn fun-btn--ghost fun-btn--small"
                    type="button"
                    onClick={() => {
                      setSearchInput('')
                      setSearch('')
                    }}
                  >✕</button>
                )}
              </form>
            </div>

            {/* Lista */}
            {loading ? (
              <div className="fun-loading">Cargando publicaciones</div>
            ) : posts && posts.length === 0 ? (
              <p className="fun-empty-state">
                {search ? 'No se encontraron publicaciones.' : 'Aún no hay publicaciones. ¡Sé el primero en compartir algo positivo!'}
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
                    onReport={() => handleReport(post.id)}
                  />
                ))}
              </div>
            )}
          </section>
        </main>

        <footer className="fun-footer">
          <p>© {new Date().getFullYear()} Foco ENB · Comunidad escolar sin hate</p>
        </footer>
      </div>
    </RulesModal>
  )
}

/* ---------- PostCard ---------- */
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
  onReport,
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
  onReport: () => void
}) {
  const [commentName, setCommentName] = useState('')
  const [commentText, setCommentText] = useState('')
  const [sending, setSending] = useState(false)
  const [commentTurnstileToken, setCommentTurnstileToken] = useState('')

  const catInfo = getCategoryInfo(post.category)

  async function submitComment(e: React.FormEvent) {
    e.preventDefault()
    if (!commentText.trim()) return
    if (process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !commentTurnstileToken) {
      showToast('Completa la verificación anti-bot')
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
        <div className="fun-post__avatar" aria-hidden="true" style={{ background: catInfo.color }}>
          {initials(post.author)}
        </div>
        <span className="fun-post__author">{post.author}</span>
        {post.isAdmin && <span className="fun-post__badge">ADMIN</span>}
        <span
          className="foco-category-badge"
          style={{
            background: catInfo.color,
            color: catInfo.color === '#FFFFFF' || catInfo.color === '#FDD835' || catInfo.color === '#FFC107' ? '#1A1A1A' : '#FFFFFF',
          }}
          title={`Categoría: ${catInfo.label}`}
        >
          {catInfo.emoji} {catInfo.label}
        </span>
        <time className="fun-post__date" dateTime={post.createdAt}>
          {formatDate(post.createdAt)}
        </time>
      </header>

      <div className="fun-post__body">{post.content}</div>

      <div className="fun-post__actions">
        <button type="button" className="fun-like-btn" onClick={() => onVote('like')}>
          <span aria-hidden="true">👍</span><span>{post.likes}</span>
        </button>
        <button type="button" className="fun-dislike-btn" onClick={() => onVote('dislike')}>
          <span aria-hidden="true">👎</span><span>{post.dislikes}</span>
        </button>
        <button type="button" className="fun-comment-toggle" onClick={onToggleComments} aria-expanded={commentsOpen}>
          💬 {post.comments.length}
        </button>
        <button type="button" className="fun-share-btn" onClick={onShare}>📨</button>
        <button type="button" className="foco-report-btn" onClick={onReport} title="Reportar">🚩</button>
        {isAdmin && (
          <button type="button" className="fun-post__delete" onClick={onDeletePost}>🗑</button>
        )}
      </div>

      {commentsOpen && (
        <div className="fun-comments fun-comments--open">
          <div className="fun-comments__list">
            {post.comments.length === 0 ? (
              <p style={{ fontSize: 13, color: '#555', margin: 0 }}>Sin comentarios. ¡Sé el primero!</p>
            ) : (
              post.comments.map((c) => (
                <article key={c.id} className="fun-comment" data-admin={c.isAdmin ? 'true' : 'false'}>
                  <header className="fun-comment__head">
                    <span className="fun-comment__author">{c.author}</span>
                    {c.isAdmin && <span className="fun-comment__badge">ADMIN</span>}
                    <time className="fun-comment__date" dateTime={c.createdAt}>{formatDate(c.createdAt)}</time>
                  </header>
                  <p className="fun-comment__text">{c.content}</p>
                  {isAdmin && (
                    <button type="button" className="fun-comment__delete" onClick={() => onDeleteComment(c.id)}>✕</button>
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
              placeholder="Comentario..."
              value={commentText}
              onChange={(e) => setCommentText(e.target.value)}
              required
            />
            <TurnstileWidget onToken={setCommentTurnstileToken} />
            <button
              className="fun-btn fun-btn--black fun-btn--small"
              type="submit"
              disabled={sending || (!!process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY && !commentTurnstileToken)}
            >{sending ? '...' : 'Comentar'}</button>
          </form>
        </div>
      )}
    </article>
  )
}
