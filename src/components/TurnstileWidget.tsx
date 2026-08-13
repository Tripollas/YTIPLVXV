'use client'

import { Turnstile } from '@marsidev/react-turnstile'
import { useState, useCallback } from 'react'

/**
 * Clave pública de Turnstile (de Cloudflare dashboard).
 * Es segura exponerla en el frontend — esa es su función.
 * Sitio: https://dash.cloudflare.com/?to=/:account/turnstile
 *
 * Modo de prueba (always passes): 1x00000000000000000000AA
 * Modo de prueba (always fails):  2x00000000000000000000AB
 * Modo de prueba (interactive):   3x00000000000000000000FF
 */
const SITE_KEY = process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY || '1x00000000000000000000AA'

/**
 * Componente que renderiza el widget de Cloudflare Turnstile
 * y expone el token al padre.
 */
export function TurnstileWidget({
  onToken,
}: {
  onToken: (token: string) => void
}) {
  const [status, setStatus] = useState<'idle' | 'loading' | 'success' | 'error'>('idle')

  const handleSuccess = useCallback((token: string) => {
    setStatus('success')
    onToken(token)
  }, [onToken])

  const handleError = useCallback(() => {
    setStatus('error')
    onToken('')
  }, [onToken])

  // Si no hay SITE_KEY configurado, no mostramos nada (modo dev sin Turnstile)
  if (!process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY) {
    return null
  }

  return (
    <div className="fun-turnstile-wrapper">
      <Turnstile
        siteKey={SITE_KEY}
        onSuccess={handleSuccess}
        onError={handleError}
        options={{
          theme: 'light',
          size: 'normal',
          language: 'es',
        }}
      />
      {status === 'error' && (
        <p className="fun-turnstile-error">
          No se pudo verificar. Recarga la página.
        </p>
      )}
    </div>
  )
}

/**
 * Hook para validar token en el servidor.
 * Llama a /api/verify-turnstile con el token.
 */
export async function verifyTurnstileToken(token: string): Promise<boolean> {
  if (!token) return false
  try {
    const res = await fetch('/api/verify-turnstile', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token }),
    })
    const data = await res.json()
    return Boolean(data?.success)
  } catch {
    return false
  }
}
