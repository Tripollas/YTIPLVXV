'use client'

/**
 * Pantalla de cierre por seguridad.
 * Se muestra cuando la página ha sido cerrada por vulneración de seguridad.
 *
 * Estilo brutalista amarillo + negro, consistente con la página.
 */

// Cambia esta variable a false para reabrir la página
const SECURITY_CLOSED = false

export function SecurityClosed() {
  if (!SECURITY_CLOSED) return null

  return (
    <div className="fun-body">
      <main className="fun-closed-screen">
        {/* Escudo de seguridad */}
        <div className="fun-closed-screen__sad" aria-hidden="true" style={{ color: 'var(--fun-black)' }}>
          <svg viewBox="0 0 120 120" width="100%" height="100%" focusable="false">
            {/* Escudo */}
            <path
              d="M60 15 L100 30 L100 60 Q100 95 60 110 Q20 95 20 60 L20 30 Z"
              fill="none"
              stroke="currentColor"
              strokeWidth="8"
              strokeLinejoin="round"
            />
            {/* Signo de exclamación */}
            <line
              x1="60"
              y1="40"
              x2="60"
              y2="70"
              stroke="currentColor"
              strokeWidth="10"
              strokeLinecap="round"
            />
            <circle cx="60" cy="85" r="6" fill="currentColor" />
          </svg>
        </div>

        <h1 className="fun-closed-screen__title" style={{ color: '#ff3b3b' }}>
          Página <span style={{ background: '#ff3b3b', color: 'var(--fun-white)' }}>cerrada</span>
        </h1>

        <p className="fun-closed-screen__message">
          <strong style={{ background: 'var(--fun-black)', color: 'var(--fun-yellow)', display: 'inline-block', padding: '4px 12px', borderRadius: '6px', marginBottom: '8px' }}>
            Por vulneración de seguridad
          </strong>
          <br />
          Se mejorará la seguridad próximamente<span style={{ display: 'inline-block', transform: 'rotate(-3deg)' }}>...</span>
        </p>

        <div className="fun-closed-screen__time-info">
          <p className="fun-closed-screen__hint" style={{ margin: 0, textAlign: 'center' }}>
            🔒 Estamos trabajando para hacer la página más segura.
            <br />
            <small style={{ display: 'block', marginTop: '8px', opacity: 0.7 }}>
              Vuelve pronto. Gracias por tu paciencia.
            </small>
          </p>
        </div>

        <p className="fun-closed-screen__auto-refresh">
          — El equipo de Fun Fun endb —
        </p>
      </main>

      <footer className="fun-footer">
        <p>© {new Date().getFullYear()} Fun Fun endb · Seguridad en mejora.</p>
      </footer>
    </div>
  )
}

export function isSecurityClosed(): boolean {
  return SECURITY_CLOSED
}
