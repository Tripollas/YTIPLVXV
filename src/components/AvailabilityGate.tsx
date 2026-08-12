'use client'

import { useEffect, useState } from 'react'

/**
 * Devuelve la hora actual (0-23) en la zona horaria de Colombia (America/Bogota).
 */
function getColombiaHour(): number {
  try {
    const formatter = new Intl.DateTimeFormat('en-US', {
      timeZone: 'America/Bogota',
      hour: 'numeric',
      hour12: false,
    })
    const hourStr = formatter.format(new Date())
    const h = parseInt(hourStr, 10)
    // A veces Intl devuelve "24" para medianoche, lo normalizamos a 0
    return isNaN(h) ? 0 : h % 24
  } catch {
    // Fallback: usar hora local del navegador
    return new Date().getHours()
  }
}

/**
 * Devuelve la hora y minutos formateados en Colombia.
 */
function getColombiaTime(): string {
  try {
    return new Intl.DateTimeFormat('es-CO', {
      timeZone: 'America/Bogota',
      hour: '2-digit',
      minute: '2-digit',
      hour12: true,
    }).format(new Date())
  } catch {
    return new Date().toLocaleTimeString('es-CO')
  }
}

/**
 * Calcula cuánto falta hasta la próxima apertura (3 PM hoy).
 * Retorna un string legible como "2h 15m".
 */
function getTimeUntilOpen(): string {
  const now = new Date()
  // 3 PM en Colombia = 20:00 UTC (Colombia es UTC-5)
  // Pero para evitar problemas con DST, calculamos con Intl
  const formatter = new Intl.DateTimeFormat('en-US', {
    timeZone: 'America/Bogota',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  })
  const parts = formatter.formatToParts(now)
  const get = (type: string) => parts.find(p => p.type === type)?.value || '0'
  const year = parseInt(get('year'), 10)
  const month = parseInt(get('month'), 10) - 1
  const day = parseInt(get('day'), 10)
  const hour = parseInt(get('hour'), 10) % 24
  const minute = parseInt(get('minute'), 10)
  const second = parseInt(get('second'), 10)

  const nowInColombia = new Date(year, month, day, hour, minute, second)
  let openTime = new Date(year, month, day, 15, 0, 0) // 3 PM hoy
  if (nowInColombia >= openTime) {
    // Ya pasó 3 PM hoy → próximo apertura es mañana 3 PM
    openTime = new Date(year, month, day + 1, 15, 0, 0)
  }

  const diffMs = openTime.getTime() - nowInColombia.getTime()
  const diffHours = Math.floor(diffMs / (1000 * 60 * 60))
  const diffMinutes = Math.floor((diffMs % (1000 * 60 * 60)) / (1000 * 60))

  if (diffHours > 0) {
    return `${diffHours}h ${diffMinutes}m`
  }
  return `${diffMinutes}m`
}

const OPEN_HOUR = 15 // 3 PM
const CLOSE_HOUR = 20 // 8 PM

type AvailabilityState = {
  isOpen: boolean
  currentHour: number
  currentTime: string
  timeUntilOpen: string
}

function checkAvailability(): AvailabilityState {
  const hour = getColombiaHour()
  return {
    isOpen: hour >= OPEN_HOUR && hour < CLOSE_HOUR,
    currentHour: hour,
    currentTime: getColombiaTime(),
    timeUntilOpen: getTimeUntilOpen(),
  }
}

/**
 * Componente que envuelve el contenido y solo lo muestra
 * durante el horario disponible (3 PM - 8 PM hora Colombia).
 * Fuera de ese horario, muestra una pantalla con carita triste.
 */
export function AvailabilityGate({ children }: { children: React.ReactNode }) {
  // Estado inicial calculado solo en el cliente (evita hydration mismatch)
  const [state, setState] = useState<AvailabilityState | null>(null)

  useEffect(() => {
    // Verificación inicial (en el cliente, después del mount)
    const update = () => setState(checkAvailability())
    update()

    // Verificar cada 30 segundos (por si la hora cambia mientras la página está abierta)
    const interval = setInterval(update, 30_000)

    // También actualizar cuando la pestaña vuelve a estar visible
    const onVisibility = () => {
      if (document.visibilityState === 'visible') update()
    }
    document.addEventListener('visibilitychange', onVisibility)

    return () => {
      clearInterval(interval)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [])

  // Mientras cargamos, no mostramos nada (evita parpadeo)
  if (!state) {
    return (
      <div className="fun-body">
        <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <div className="fun-loading">Cargando...</div>
        </div>
      </div>
    )
  }

  // Si está dentro del horario, mostrar el contenido normal
  if (state.isOpen) {
    return <>{children}</>
  }

  // Si está fuera del horario, mostrar pantalla de carita triste
  return (
    <div className="fun-body">
      <main className="fun-closed-screen">
        <div className="fun-closed-screen__sad" aria-hidden="true">
          <svg viewBox="0 0 120 120" width="100%" height="100%" focusable="false">
            <circle cx="42" cy="50" r="8" />
            <circle cx="78" cy="50" r="8" />
            <path
              d="M32 88 Q60 60 88 88"
              fill="none"
              stroke="currentColor"
              strokeWidth="10"
              strokeLinecap="round"
            />
          </svg>
        </div>

        <h1 className="fun-closed-screen__title">¡Aún no es la hora!</h1>

        <p className="fun-closed-screen__message">
          Fun Fun endb solo está disponible de
          <br />
          <strong>3:00 PM a 8:00 PM</strong> (hora de Colombia).
        </p>

        <div className="fun-closed-screen__time-info">
          <div className="fun-closed-screen__time-row">
            <span className="fun-closed-screen__time-label">Hora actual en Colombia:</span>
            <span className="fun-closed-screen__time-value">{state.currentTime}</span>
          </div>
          <div className="fun-closed-screen__time-row">
            <span className="fun-closed-screen__time-label">Vuelve en aproximadamente:</span>
            <span className="fun-closed-screen__time-value fun-closed-screen__time-value--highlight">
              {state.timeUntilOpen}
            </span>
          </div>
        </div>

        <p className="fun-closed-screen__hint">
          Vuelve más tarde, ¡te estaremos esperando! 😊
        </p>

        <p className="fun-closed-screen__auto-refresh">
          Esta página se actualiza automáticamente.
        </p>
      </main>

      <footer className="fun-footer">
        <p>© {new Date().getFullYear()} Fun Fun endb · Hecho con cariño amarillo.</p>
      </footer>
    </div>
  )
}
