'use client'

import { useEffect, useState } from 'react'

/**
 * Foco ENB — La página está SIEMPRE ABIERTA (24/7).
 *
 * Antes había un horario 3 PM - 8 PM, pero se quitó por decisión del admin.
 * Este componente ahora solo pasa el contenido.
 *
 * Se conserva el componente para no romper las importaciones en page.tsx
 * y post/[id]/page.tsx.
 */
export function AvailabilityGate({ children }: { children: React.ReactNode }) {
  return <>{children}</>
}
