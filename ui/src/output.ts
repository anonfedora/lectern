import { listen } from '@tauri-apps/api/event'
import { call, type Frame } from './api'
import { SlideView } from './slide'
import './slide.css'

const root = document.getElementById('stage')!
document.body.style.cssText = 'margin:0;background:#000;cursor:none'
root.style.cssText = 'width:100vw;height:100vh'
const view = new SlideView(root)

async function start() {
  // Fonts first: measuring with a stand-in font would size the words wrongly.
  await Promise.all(['400 40px "Gentium Book Plus"', '400 40px "Fira Sans"', '500 40px "Fira Sans"'].map((f) => document.fonts.load(f, 'Aɗƙƴ'))).catch(() => {})
  let seen = -1
  const show = (f: Frame) => { if (f.revision >= seen) { seen = f.revision; view.update(f) } }
  await listen<Frame>('frame', (e) => show(e.payload))
  show(await call<Frame>('frame'))
}
start()
addEventListener('resize', () => view.redraw())
// Lets the app notice if this page ever stops running, and reload it.
setInterval(() => call('pulse').catch(() => {}), 5000)
