'use client'

import { useEffect, useState, useRef } from 'react'

type Notification = {
  id: string
  userId: string
  postId: string
  commentId: string | null
  actorName: string
  read: boolean
  createdAt: string
}

type FeedStatus = {
  totalPosts: number
  latestPostCreatedAt: string | null
  unreadNotifications: number
}

function timeAgo(iso: string): string {
  const diff = Date.now() - new Date(iso).getTime()
  const min = Math.floor(diff / 60000)
  if (min < 1) return 'ahora mismo'
  if (min < 60) return `hace ${min} min`
  const hours = Math.floor(min / 60)
  if (hours < 24) return `hace ${hours}h`
  const days = Math.floor(hours / 24)
  return `hace ${days}d`
}

/**
 * Hook que poll /api/feed-status cada 30s.
 * Devuelve:
 * - feedStatus: estado actual
 * - newPostsCount: cuántos posts nuevos hay desde la última visita
 * - refresh: función para forzar el fetch
 * - markSeen: marca los posts actuales como "vistos" (resetea newPostsCount)
 */
export function useFeedStatus() {
  const [feedStatus, setFeedStatus] = useState<FeedStatus | null>(null)
  const [newPostsCount, setNewPostsCount] = useState(0)
  const [lastSeenTotal, setLastSeenTotal] = useState<number | null>(null)

  const fetchStatus = async () => {
    try {
      const res = await fetch('/api/feed-status', { cache: 'no-store' })
      const data = await res.json()
      if (!res.ok) return

      setFeedStatus(data)

      // Detectar nuevos posts solo si ya teníamos un valor previo
      if (lastSeenTotal !== null && data.totalPosts > lastSeenTotal) {
        setNewPostsCount(data.totalPosts - lastSeenTotal)
      }
    } catch {
      // silencioso
    }
  }

  useEffect(() => {
    const trigger = () => fetchStatus()
    trigger()
    const interval = setInterval(trigger, 30_000)

    const onVisibility = () => {
      if (document.visibilityState === 'visible') trigger()
    }
    document.addEventListener('visibilitychange', onVisibility)

    return () => {
      clearInterval(interval)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [lastSeenTotal])

  const markSeen = () => {
    if (feedStatus) {
      setLastSeenTotal(feedStatus.totalPosts)
      setNewPostsCount(0)
    }
  }

  return { feedStatus, newPostsCount, refresh: fetchStatus, markSeen }
}

/**
 * Campana de notificaciones (esquina superior derecha).
 * Muestra badge con número de notificaciones no leídas.
 * Click → despliega lista de notificaciones.
 */
export function BellNotifications() {
  const [unread, setUnread] = useState(0)
  const [notifications, setNotifications] = useState<Notification[]>([])
  const [open, setOpen] = useState(false)
  const dropdownRef = useRef<HTMLDivElement>(null)
  const bellRef = useRef<HTMLButtonElement>(null)

  const fetchUnread = async () => {
    try {
      const res = await fetch('/api/notifications', { cache: 'no-store' })
      const data = await res.json()
      if (!res.ok) return
      setUnread(data.unreadCount || 0)
      if (open) setNotifications(data.notifications || [])
    } catch {
      // silencioso
    }
  }

  useEffect(() => {
    const trigger = () => fetchUnread()
    trigger()
    const interval = setInterval(trigger, 30_000)

    const onVisibility = () => {
      if (document.visibilityState === 'visible') trigger()
    }
    document.addEventListener('visibilitychange', onVisibility)

    return () => {
      clearInterval(interval)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [open])

  // Cerrar dropdown al hacer click fuera
  useEffect(() => {
    if (!open) return
    const onClick = (e: MouseEvent) => {
      if (
        dropdownRef.current &&
        !dropdownRef.current.contains(e.target as Node) &&
        bellRef.current &&
        !bellRef.current.contains(e.target as Node)
      ) {
        setOpen(false)
      }
    }
    document.addEventListener('mousedown', onClick)
    return () => document.removeEventListener('mousedown', onClick)
  }, [open])

  const toggleOpen = () => {
    const newOpen = !open
    setOpen(newOpen)
    if (newOpen && unread > 0) {
      // Marcar como leídas
      fetch('/api/notifications/mark-read', { method: 'POST' }).then(() => {
        setUnread(0)
      })
    }
  }

  return (
    <div className="fun-bell-wrapper">
      <button
        ref={bellRef}
        type="button"
        className="fun-bell"
        onClick={toggleOpen}
        aria-label={`Notificaciones${unread > 0 ? ` (${unread} sin leer)` : ''}`}
      >
        <span className="fun-bell__icon" aria-hidden="true">🔔</span>
        {unread > 0 && (
          <span className="fun-bell__badge" aria-hidden="true">
            {unread > 9 ? '9+' : unread}
          </span>
        )}
        {unread > 0 && <span className="fun-bell__ring" aria-hidden="true" />}
      </button>

      {open && (
        <div ref={dropdownRef} className="fun-bell-dropdown" role="dialog">
          <div className="fun-bell-dropdown__header">
            <span>🔔 Notificaciones</span>
            <button
              type="button"
              className="fun-bell-dropdown__close"
              onClick={() => setOpen(false)}
              aria-label="Cerrar"
            >
              ✕
            </button>
          </div>
          <div className="fun-bell-dropdown__list">
            {notifications.length === 0 ? (
              <p className="fun-bell-dropdown__empty">
                No tienes notificaciones aún.
                <br />
                <small>Cuando alguien comente tus publicaciones, lo verás aquí.</small>
              </p>
            ) : (
              notifications.map((n) => (
                <a
                  key={n.id}
                  href={`/post/${n.postId}`}
                  className={`fun-bell-item${!n.read ? ' fun-bell-item--unread' : ''}`}
                >
                  <span className="fun-bell-item__icon" aria-hidden="true">💬</span>
                  <span className="fun-bell-item__content">
                    <strong>{n.actorName}</strong> comentó tu publicación
                    <span className="fun-bell-item__time">{timeAgo(n.createdAt)}</span>
                  </span>
                </a>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  )
}
