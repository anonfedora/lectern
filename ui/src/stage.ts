import { listen } from '@tauri-apps/api/event'
import { call, type Frame } from './api'
import { clockText } from './slide'
import './slide.css'
import './stage.css'

const root = document.getElementById('stage')!
root.innerHTML = '<header><span id="t"></span><span id="timer"></span><time id="c"></time></header><main id="now"></main><p id="ref"></p><section><h2>Next</h2><p id="next"></p></section>'
const $ = (id: string) => document.getElementById(id)!
let last: Frame | null = null

function draw(f: Frame) {
  last = f
  const hidden = { show: '', black: 'Screen is black', clear: 'Words are hidden', logo: 'Logo is showing' }[f.screen]
  $('t').textContent = [f.title, f.total > 1 ? `${f.position} of ${f.total}` : ''].filter(Boolean).join('  ')
  $('ref').textContent = hidden || (f.kind === 'image' ? '' : f.slide?.label ?? '')
  $('next').textContent = f.next ? (f.next.body || 'Picture') : 'Nothing after this'
  const now = $('now')
  now.textContent = f.slide ? f.slide.body || 'Picture' : 'Nothing on screen'
  let px = innerHeight * 0.1
  now.style.fontSize = `${px}px`
  while (now.scrollHeight > now.clientHeight + 2 && px > 18) { px *= 0.93; now.style.fontSize = `${px}px` }
}
const tick = () => {
  $('c').textContent = new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })
  $('timer').textContent = last?.timer ? `${last.timer.label} ${clockText(last.timer.ends)}` : ''
}
tick()
setInterval(tick, 1000)
listen<Frame>('frame', (e) => draw(e.payload)).then(() => call<Frame>('frame')).then(draw)
addEventListener('resize', () => last && draw(last))
document.fonts.ready.then(() => last && draw(last))
