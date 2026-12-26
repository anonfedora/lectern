// Draws a slide. The projector and the operator's small monitors share this code,
// so what the operator sees is what the church sees.
import type { Background, Frame, Slide, Theme } from './api'
import { fileUrl } from './api'

export const FONT: Record<string, string> = { serif: '"Gentium Book Plus", serif', sans: '"Fira Sans", sans-serif' }

export function backgroundCss(b: Background): string {
  if (b.kind === 'color') return b.color
  if (b.kind === 'gradient') return `linear-gradient(${b.angle}deg, ${b.from}, ${b.to})`
  const d = b.dim / 100
  return `linear-gradient(rgba(0,0,0,${d}), rgba(0,0,0,${d})), url("${fileUrl(b.path)}") center / cover`
}

const el = (cls: string, parent: HTMLElement) => { const e = document.createElement('div'); e.className = cls; parent.append(e); return e }

export class SlideView {
  private bg: HTMLElement
  private layers: [HTMLElement, HTMLElement]
  private mark: HTMLImageElement
  private big: HTMLImageElement
  private front = 0
  private words = ''
  private bgNow = ''
  private notice: HTMLElement
  private noticeNow = ''
  private frame: Frame | null = null

  constructor(private root: HTMLElement, private fade = true) {
    root.classList.add('sv')
    this.bg = el('sv-bg', root)
    this.layers = [el('sv-layer', root), el('sv-layer', root)]
    this.big = root.appendChild(document.createElement('img'))
    this.big.className = 'sv-big'
    this.mark = root.appendChild(document.createElement('img'))
    this.mark.className = 'sv-mark'
    this.notice = el('sv-notice', root)
    for (const i of [this.big, this.mark]) { i.alt = ''; i.onerror = () => { i.style.display = 'none' } }
  }

  update(f: Frame) {
    this.frame = f
    const { theme: t, logo } = f
    const black = f.screen === 'black'
    const css = backgroundCss(t.background)
    if (css !== this.bgNow) { this.bg.style.background = css; this.bgNow = css }
    this.bg.style.opacity = black ? '0' : '1'

    const slide = f.screen === 'show' ? f.slide : null
    // Redraw words only when they changed, so nothing flickers.
    const key = JSON.stringify([slide, t, f.kind, this.root.clientWidth, this.root.clientHeight])
    if (key !== this.words) {
      this.words = key
      const [next, old] = [this.layers[1 - this.front], this.layers[this.front]]
      next.replaceChildren()
      if (slide) draw(next, slide, t, f.kind, this.root.clientWidth, this.root.clientHeight)
      const ms = this.fade ? '180ms' : '0ms'
      next.style.transition = old.style.transition = `opacity ${ms} linear`
      next.style.opacity = '1'
      old.style.opacity = '0'
      this.front = 1 - this.front
    }

    const src = logo.path ? fileUrl(logo.path) : ''
    const h = this.root.clientHeight
    if (src && this.mark.src !== src) { this.mark.src = src; this.big.src = src }
    this.big.style.display = src && f.screen === 'logo' ? 'block' : 'none'
    const show = !!src && logo.watermark && !black && f.screen !== 'logo'
    Object.assign(this.mark.style, {
      display: show ? 'block' : 'none', height: `${(h * logo.size) / 100}px`, opacity: String(logo.opacity / 100),
      top: logo.corner[0] === 't' ? '4%' : 'auto', bottom: logo.corner[0] === 'b' ? '4%' : 'auto',
      left: logo.corner[1] === 'l' ? '2.5%' : 'auto', right: logo.corner[1] === 'r' ? '2.5%' : 'auto',
    })

    const notice = f.notice ?? ''
    if (notice !== this.noticeNow) {
      this.noticeNow = notice
      this.notice.textContent = notice
      this.notice.classList.toggle('in', !!notice)
    }
  }

  redraw() { if (this.frame) this.update(this.frame) }
}

function draw(layer: HTMLElement, s: Slide, t: Theme, kind: string, w: number, h: number) {
  if (s.image) {
    const i = document.createElement('img')
    i.src = fileUrl(s.image)
    i.alt = ''
    i.className = 'sv-image'
    layer.append(i)
    if (s.label) { const c = el('sv-credit', layer); c.textContent = s.label; c.style.fontSize = `${Math.max(9, h * 0.018)}px` }
    return
  }
  const box = el('sv-box', layer)
  Object.assign(box.style, {
    padding: `${h * 0.08}px ${w * 0.07}px`, color: t.text, fontFamily: FONT[t.font] ?? FONT.sans, textAlign: t.align,
    justifyContent: t.position === 'top' ? 'flex-start' : t.position === 'bottom' ? 'flex-end' : 'center',
    textShadow: t.shadow ? '0 .04em .18em rgba(0,0,0,.65)' : 'none',
  })
  const inner = el('sv-inner', box)
  const label = (text: string) => { const l = el('sv-label', inner); l.textContent = text; l.style.color = t.accent }
  const a = el('sv-words', inner)
  a.textContent = s.body
  if (kind === 'scripture') label(s.label)
  if (s.body2) {
    const b = el('sv-words sv-second', inner)
    b.textContent = s.body2
    if (s.label2) label(s.label2)
  }
  // Largest size that fits. Eight steps is exact to well under a pixel.
  const room = h * 0.84
  let lo = h * 0.022, hi = (h * t.maxSize) / 100
  const fits = (px: number) => { inner.style.fontSize = `${px}px`; return inner.scrollHeight <= room && inner.scrollWidth <= inner.clientWidth + 1 }
  if (!fits(hi)) { for (let i = 0; i < 9; i++) { const m = (lo + hi) / 2; if (fits(m)) lo = m; else hi = m } fits(lo) }
}
