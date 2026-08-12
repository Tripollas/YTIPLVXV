'use client'

/**
 * Banner que aparece fijo arriba en toda la página cuando hay mensajes nuevos.
 * Se muestra cuando newPostsCount > 0.
 *
 * Props:
 * - count: número de posts nuevos
 * - onReload: qué hacer al hacer click (típicamente: window.location.reload())
 */
export function NewPostsBanner({
  count,
  onReload,
}: {
  count: number
  onReload: () => void
}) {
  if (count <= 0) return null

  const word = count === 1 ? 'mensaje nuevo' : 'mensajes nuevos'

  return (
    <div className="fun-new-posts-banner" role="status" aria-live="polite">
      <button
        type="button"
        className="fun-new-posts-banner__btn"
        onClick={onReload}
      >
        <span className="fun-new-posts-banner__icon" aria-hidden="true">🔄</span>
        <span className="fun-new-posts-banner__text">
          Recarga ahora para ver <strong>{count} {word}</strong>
        </span>
        <span className="fun-new-posts-banner__arrow" aria-hidden="true">↻</span>
      </button>
    </div>
  )
}
