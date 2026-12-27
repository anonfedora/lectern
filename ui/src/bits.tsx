import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { Deck, Frame, Live, Settings, Slide, Theme, Timer } from './api'
import { SlideView } from './slide'

const paths: Record<string, string> = {
  search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4.5 4.5', plus: 'M12 5v14M5 12h14', up: 'M6 15l6-6 6 6', down: 'M6 9l6 6 6-6', close: 'M6 6l12 12M18 6L6 18',
  mic: 'M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM6 11.5a6 6 0 0 0 12 0M12 17.5V21', screen: 'M3 5h18v11H3zM8 20h8', left: 'M15 6l-6 6 6 6', right: 'M9 6l6 6-6 6', edit: 'M4 20l1-4L16 5l3 3L8 19z',
}
export const Icon = ({ name }: { name: keyof typeof paths | string }) => (
  <svg className="icon" viewBox="0 0 24 24" aria-hidden="true"><path d={paths[name]} /></svg>
)

export function Modal({ open, onClose, title, children }: { open: boolean; onClose: () => void; title: string; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const d = ref.current
    if (!d) return
    if (open && !d.open) d.showModal()
    if (!open && d.open) d.close()
  }, [open])
  return (
    <dialog ref={ref} className="modal" onClose={onClose} onCancel={onClose} onClick={(e) => { if (e.target === ref.current) onClose() }}>
      <header><h2>{title}</h2><button aria-label="Close" onClick={onClose}><Icon name="close" /></button></header>
      <div className="modal-body">{children}</div>
    </dialog>
  )
}

export function Monitor({ frame, label }: { frame: Frame; label: string }) {
  const host = useRef<HTMLDivElement>(null)
  const view = useRef<SlideView>(undefined)
  useEffect(() => {
    view.current = new SlideView(host.current!, false)
    const o = new ResizeObserver(() => view.current?.redraw())
    o.observe(host.current!)
    document.fonts.ready.then(() => view.current?.redraw())
    return () => { o.disconnect(); view.current?.destroy(); host.current?.replaceChildren() }
  }, [])
  useEffect(() => { view.current?.update(frame) })
  return <div className="monitor" ref={host} role="img" aria-label={label} />
}

export function frameOf(deck: Deck | null, screen: Live['screen'], themes: Theme[], s: Settings, slide?: Slide, notice: string | null = null, timer: Timer | null = null): Frame {
  const id = deck?.kind === 'song' ? s.songTheme : s.theme
  return {
    revision: 0, screen, kind: deck?.kind ?? 'scripture', slide: slide ?? deck?.slides[deck.index] ?? null, next: null, title: deck?.title ?? '', position: 0, total: 0,
    theme: themes.find((t) => t.id === id) ?? themes[0], logo: s.logo, notice, timer,
  }
}

/** Ticks on its own, client-side, from the clock this computer already has — no need to ask the backend again each second. */
export function Countdown({ ends }: { ends: number }) {
  const [now, setNow] = useState(() => Date.now() / 1000)
  useEffect(() => { const t = setInterval(() => setNow(Date.now() / 1000), 1000); return () => clearInterval(t) }, [])
  const left = Math.max(0, Math.round(ends - now))
  const h = Math.floor(left / 3600), m = Math.floor((left % 3600) / 60), s = left % 60
  const pad = (n: number) => String(n).padStart(2, '0')
  return <time>{h ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`}</time>
}

export const Field = ({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) => (
  <label className="field"><span>{label}</span>{children}{hint && <small>{hint}</small>}</label>
)
export const Switch = ({ label, on, set, hint }: { label: string; on: boolean; set: (v: boolean) => void; hint?: string }) => (
  <label className="switch"><input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} /><span className="track" aria-hidden="true" /><span>{label}{hint && <small>{hint}</small>}</span></label>
)
