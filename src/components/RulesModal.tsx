'use client'

import { useState, useEffect } from 'react'

const STORAGE_KEY = 'foco_enb_accepted_rules'

const RULES = [
  {
    icon: '🚫',
    title: 'No bullying ni chismes',
    desc: 'No insultes, no difundas rumores, no te burles de nadie. Trata a los demás como quieres que te traten.',
  },
  {
    icon: '🔞',
    title: 'No contenido sexual',
    desc: 'Quedan prohibidas las insinuaciones, bromas sexuales o cualquier contenido que exponga la intimidad de alguien.',
  },
  {
    icon: '✊',
    title: 'No discriminación',
    desc: 'Cero racismo, homofobia, sexismo o burla por apariencia, etnia, religión u orientación.',
  },
  {
    icon: '⚔️',
    title: 'No amenazas',
    desc: 'No publiques amenazas de violencia, ni siquiera como broma. "Nos damos golpe" se toma en serio.',
  },
  {
    icon: '🤖',
    title: 'Moderación por IA',
    desc: 'Cada publicación pasa por IA que detecta contenido inapropiado. Si es dudosa, va a revisión manual del admin.',
  },
  {
    icon: '🚩',
    title: 'Reporta lo que esté mal',
    desc: 'Si ves algo que no debería estar, usa el botón "Reportar". El admin lo revisará.',
  },
  {
    icon: '📍',
    title: 'Tu IP queda registrada',
    desc: 'Para prevenir abusos graves, tu IP se registra al publicar. Solo se usa si hay amenazas reales o delito.',
  },
  {
    icon: '⚖️',
    title: 'Consecuencias legales',
    desc: 'Ciberacoso y difamación son delito en Colombia (Ley 1273 de 2009). Eres responsable de lo que escribes.',
  },
]

export function RulesModal({ children }: { children: React.ReactNode }) {
  const [accepted, setAccepted] = useState(false)
  const [checked, setChecked] = useState(false)
  const [mounted, setMounted] = useState(false)

  useEffect(() => {
    const init = () => {
      setMounted(true)
      try {
        const v = localStorage.getItem(STORAGE_KEY)
        if (v === 'true') setAccepted(true)
      } catch {}
    }
    init()
  }, [])

  function handleAccept() {
    if (!checked) return
    try {
      localStorage.setItem(STORAGE_KEY, 'true')
    } catch {}
    setAccepted(true)
  }

  // SSR: no mostrar nada hasta montar para evitar hydration mismatch
  if (!mounted) return null

  // Si ya aceptó, mostrar contenido normal
  if (accepted) return <>{children}</>

  // Si no, mostrar modal de reglas
  return (
    <div className="foco-rules-overlay">
      <div className="foco-rules-modal">
        <div className="foco-rules-modal__header">
          <div className="foco-rules-modal__logo" aria-hidden="true">
            {/* Logo Foco ENB */}
            <svg viewBox="0 0 100 100" width="64" height="64">
              <circle cx="50" cy="50" r="48" fill="#2D9CDB" stroke="#000" strokeWidth="4" />
              <circle cx="36" cy="42" r="8" fill="#fff" stroke="#000" strokeWidth="3" />
              <circle cx="64" cy="42" r="8" fill="#fff" stroke="#000" strokeWidth="3" />
              <circle cx="36" cy="44" r="4" fill="#000" />
              <circle cx="64" cy="44" r="4" fill="#000" />
              <path d="M30 62 Q50 80 70 62" fill="none" stroke="#000" strokeWidth="4" strokeLinecap="round" />
            </svg>
          </div>
          <h1 className="foco-rules-modal__title">Foco ENB</h1>
          <p className="foco-rules-modal__subtitle">Antes de entrar, lee las reglas</p>
        </div>

        <div className="foco-rules-modal__list">
          {RULES.map((rule, i) => (
            <div key={i} className="foco-rule-item">
              <div className="foco-rule-item__icon" aria-hidden="true">{rule.icon}</div>
              <div className="foco-rule-item__content">
                <h3 className="foco-rule-item__title">{rule.title}</h3>
                <p className="foco-rule-item__desc">{rule.desc}</p>
              </div>
            </div>
          ))}
        </div>

        <label className="foco-rules-modal__check">
          <input
            type="checkbox"
            checked={checked}
            onChange={(e) => setChecked(e.target.checked)}
          />
          <span>Leí todas las reglas y acepto comportarme con respeto</span>
        </label>

        <button
          className="foco-rules-modal__btn"
          type="button"
          onClick={handleAccept}
          disabled={!checked}
        >
          {checked ? '✓ Entrar a Foco ENB' : 'Marca la casilla para entrar'}
        </button>

        <p className="foco-rules-modal__footer">
          Al entrar aceptas las reglas. Si las rompes, tu publicación se bloquea y puedes ser reportado.
        </p>
      </div>
    </div>
  )
}
