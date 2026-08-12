'use client'

/**
 * Pantalla de redirección que se muestra cuando el sitio se ha movido.
 * Sigue el estilo brutalista amarillo + negro de Fun Fun endb.
 *
 * Se activa con la variable de entorno SHOW_REDIRECT_MESSAGE=true.
 * Solo debe configurarse en Vercel (NO en Netlify).
 */
export function RedirectMessage() {
  return (
    <div className="fun-body">
      <main className="fun-redirect-screen">
        <div className="fun-redirect-screen__icon" aria-hidden="true">
          <svg viewBox="0 0 120 120" width="100%" height="100%" focusable="false">
            {/* Cara confundida */}
            <circle cx="42" cy="48" r="9" />
            <circle cx="78" cy="48" r="9" />
            {/* Cejas levantadas */}
            <path
              d="M30 32 L52 28"
              fill="none"
              stroke="currentColor"
              strokeWidth="6"
              strokeLinecap="round"
            />
            <path
              d="M68 28 L90 32"
              fill="none"
              stroke="currentColor"
              strokeWidth="6"
              strokeLinecap="round"
            />
            {/* Boca ondulada (confundida) */}
            <path
              d="M35 82 Q50 72 60 82 Q70 92 85 82"
              fill="none"
              stroke="currentColor"
              strokeWidth="8"
              strokeLinecap="round"
            />
          </svg>
        </div>

        <h1 className="fun-redirect-screen__title">
          Upss<span>...</span>
        </h1>

        <p className="fun-redirect-screen__message">
          Parece que <strong>no estás</strong> en el link correcto.
        </p>

        <div className="fun-redirect-screen__hint-box">
          <p className="fun-redirect-screen__hint-text">
            📲 Mira en las <strong>historias de Instagram</strong> para
            encontrar el link correcto.
          </p>
        </div>

        <p className="fun-redirect-screen__footer">
          (No es un error, solo mudamos la página)
        </p>
      </main>

      <footer className="fun-footer">
        <p>© {new Date().getFullYear()} Fun Fun endb · Busca el link nuevo en Instagram.</p>
      </footer>
    </div>
  )
}
