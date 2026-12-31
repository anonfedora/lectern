// Draws a slide. The projector and the operator's small monitors share this code,
// so what the operator sees is what the church sees.
import type { Background, Frame, Slide, Theme, Timer } from './api'
import { fileUrl } from './api'

export const FONT: Record<string, string> = { serif: '"Gentium Book Plus", serif', sans: '"Fira Sans", sans-serif' }

export function backgroundCss(b: Background): string {
  if (b.kind === 'color') return b.color
  if (b.kind === 'gradient') return `linear-gradient(${b.angle}deg, ${b.from}, ${b.to})`
  const d = b.dim / 100
  return `linear-gradient(rgba(0,0,0,${d}), rgba(0,0,0,${d})), url("${fileUrl(b.path)}") center / cover`
}

const el = (cls: string, parent: HTMLElement) => { const e = document.createElement('div'); e.className = cls; parent.append(e); return e }

export function clockText(ends: number): string {
  const left = Math.max(0, Math.round(ends - Date.now() / 1000))
  const h = Math.floor(left / 3600), m = Math.floor((left % 3600) / 60), s = left % 60
  const pad = (n: number) => String(n).padStart(2, '0')
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`
}

export class SlideView {
  private bg: HTMLElement
  private layers: [HTMLElement, HTMLElement]
  private markImg: HTMLImageElement
  private markVideo: HTMLVideoElement
  private big: HTMLImageElement
  private front = 0
  private words = ''
  private bgNow = ''
  private notice: HTMLElement
  private noticeViewport: HTMLElement
  private noticeTrack: HTMLElement
  private noticeCopyA: HTMLElement
  private noticeCopyB: HTMLElement
  private noticeNow = ''
  private noticeMeasureKey = ''
  private timerEl: HTMLElement
  private timerLabel: HTMLElement
  private timerClock: HTMLElement
  private timerBig: HTMLElement
  private timerKey = ''
  private timerInfo: Timer | null = null
  private timerTick: ReturnType<typeof setInterval>
  private frame: Frame | null = null

  constructor(private root: HTMLElement, private fade = true) {
    root.classList.add('sv')
    this.bg = el('sv-bg', root)
    this.layers = [el('sv-layer', root), el('sv-layer', root)]
    this.big = root.appendChild(document.createElement('img'))
    this.big.className = 'sv-big'
    this.markImg = root.appendChild(document.createElement('img'))
    this.markImg.className = 'sv-mark'
    this.markVideo = root.appendChild(document.createElement('video'))
    this.markVideo.className = 'sv-mark'
    this.markVideo.muted = true
    this.markVideo.loop = true
    this.markVideo.playsInline = true
    this.markVideo.style.display = 'none'
    this.notice = el('sv-notice', root)
    this.notice.innerHTML =
      '<svg class="sv-notice-icon" viewBox="0 0 24 24" fill="currentColor"><path d="M3 10v4a1 1 0 0 0 1 1h2l5 4V5L6 9H4a1 1 0 0 0-1 1z"/><path d="M14 8.5a4 4 0 0 1 0 7M17 6a7 7 0 0 1 0 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>' +
      '<span class="sv-notice-div"></span>' +
      '<b class="sv-notice-label">NOTICE:</b>'
    this.noticeViewport = el('sv-notice-text', this.notice)
    this.noticeTrack = el('sv-notice-track', this.noticeViewport)
    this.noticeCopyA = document.createElement('span')
    this.noticeCopyB = document.createElement('span')
    this.noticeTrack.append(this.noticeCopyA, this.noticeCopyB)
    this.timerEl = el('sv-timer', root)
    this.timerLabel = el('sv-timer-label', this.timerEl)
    this.timerClock = document.createElement('time')
    this.timerClock.className = 'sv-timer-clock'
    this.timerEl.append(this.timerClock)
    this.timerBig = el('sv-timer-big', root)
    this.timerTick = setInterval(() => this.applyTimer(), 500)
    for (const i of [this.big, this.markImg]) { i.alt = ''; i.onerror = () => { i.style.display = 'none' } }
    this.markVideo.onerror = () => { this.markVideo.style.display = 'none' }
  }

  destroy() { clearInterval(this.timerTick) }

  /** The corner clock and, inside the last 20 seconds, a large one in the middle of the screen. */
  private applyTimer() {
    const t = this.timerInfo
    this.timerClock.textContent = t ? clockText(t.ends) : ''
    this.timerEl.classList.toggle('in', !!t)
    const left = t ? Math.ceil(t.ends - Date.now() / 1000) : 0
    const big = !!t && left > 0 && left <= 20
    this.timerBig.textContent = big ? String(left) : ''
    this.timerBig.classList.toggle('in', big)
  }

  /** Fits on one line when it can; otherwise scrolls right-to-left, looping, instead of wrapping or widening the bar. */
  private applyNoticeScroll(text: string) {
    this.noticeTrack.classList.remove('scrolling')
    this.noticeCopyB.textContent = ''
    this.noticeCopyB.style.marginLeft = '0'
    const viewport = this.noticeViewport.clientWidth
    const width = this.noticeCopyA.scrollWidth
    if (width <= viewport) return
    const gap = Math.max(32, viewport * 0.1)
    this.noticeCopyB.textContent = text
    this.noticeCopyB.style.marginLeft = `${gap}px`
    const shift = width + gap
    this.noticeTrack.style.setProperty('--sv-shift', `${shift}px`)
    // Fast enough to be unmistakably moving within a glance, not a slow crawl that reads as still.
    this.noticeTrack.style.setProperty('--sv-duration', `${Math.max(3, shift / 120)}s`)
    this.noticeTrack.classList.add('scrolling')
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
      // Small preview monitors always cut, however the theme is set, so a busy operator screen
      // full of them never has several things animating across it at once.
      const kind = this.fade ? t.transition.kind : 'cut'
      const ms = kind === 'cut' ? 0 : t.transition.ms
      if (kind === 'slide') {
        next.style.transition = old.style.transition = 'none'
        next.style.transform = 'translateX(100%)'
        old.style.transform = 'translateX(0)'
        next.style.opacity = old.style.opacity = '1'
        next.offsetHeight // force layout, so the transition below animates from this starting point
        next.style.transition = old.style.transition = `transform ${ms}ms ease`
        next.style.transform = 'translateX(0)'
        old.style.transform = 'translateX(-100%)'
      } else {
        next.style.transition = old.style.transition = `opacity ${ms}ms linear`
        next.style.transform = old.style.transform = ''
        next.style.opacity = '1'
        old.style.opacity = '0'
      }
      this.front = 1 - this.front
    }

    const src = logo.path ? fileUrl(logo.path) : ''
    const h = this.root.clientHeight
    // A video logo only animates in the corner watermark - the full-screen Logo button still
    // wants a still picture, so .big is left alone and simply hides itself (onerror) for a video.
    const isVideo = /\.(mp4|webm|mov|m4v)$/i.test(logo.path ?? '')
    if (src && this.big.src !== src) this.big.src = src
    this.big.style.display = src && f.screen === 'logo' ? 'block' : 'none'
    const mark = isVideo ? this.markVideo : this.markImg
    const idle = isVideo ? this.markImg : this.markVideo
    idle.style.display = 'none'
    if (src && mark.src !== src) { mark.src = src; if (isVideo) this.markVideo.play().catch(() => {}) }
    const show = !!src && logo.watermark && !black && f.screen !== 'logo'
    Object.assign(mark.style, {
      display: show ? 'block' : 'none', height: `${(h * logo.size) / 100}px`, opacity: String(logo.opacity / 100),
      top: logo.corner[0] === 't' ? '4%' : 'auto', bottom: logo.corner[0] === 'b' ? '4%' : 'auto',
      left: logo.corner[1] === 'l' ? '2.5%' : 'auto', right: logo.corner[1] === 'r' ? '2.5%' : 'auto',
    })

    const notice = f.notice ?? ''
    if (notice !== this.noticeNow) {
      this.noticeNow = notice
      this.noticeCopyA.textContent = notice
      this.notice.classList.toggle('in', !!notice)
    }
    // Re-measure whenever the text or the available width changes — never while either is the same,
    // so an already-running scroll doesn't restart and stutter.
    const measureKey = notice + '|' + this.root.clientWidth
    if (notice && measureKey !== this.noticeMeasureKey) { this.noticeMeasureKey = measureKey; this.applyNoticeScroll(notice) }
    else if (!notice) { this.noticeMeasureKey = '' }

    const timerKey = JSON.stringify(f.timer)
    if (timerKey !== this.timerKey) {
      this.timerKey = timerKey
      this.timerInfo = f.timer
      this.timerLabel.textContent = f.timer?.label ?? ''
      this.applyTimer()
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
