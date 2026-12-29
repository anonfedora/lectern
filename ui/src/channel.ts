// The channel player: a plain <video>, full screen, fed whichever address the operator
// chose - a direct stream, or one picked from a parsed channel list. Never touches the
// normal Scripture/Song/Image/Text pipeline; this window exists only while a channel plays.
import { listen } from '@tauri-apps/api/event'
import Hls from 'hls.js'
import { call } from './api'

document.body.style.cssText = 'margin:0;background:#000;cursor:none;overflow:hidden'
const video = document.getElementById('v') as HTMLVideoElement
video.style.cssText = 'position:fixed;inset:0;width:100vw;height:100vh;object-fit:contain;background:#000'

let hls: Hls | null = null
let current = ''
let retry: ReturnType<typeof setTimeout> | undefined

function stop() {
  clearTimeout(retry)
  retry = undefined
  if (hls) { hls.destroy(); hls = null }
}

function play(address: string) {
  stop()
  current = address
  video.removeAttribute('src')
  video.load()
  const looksLikeHls = /\.m3u8(\?|$)/i.test(address)
  // Prefer the OS's own HLS support where it exists (Safari/WebKit); hls.js fills the gap
  // on engines that lack it (Windows, Linux) without needing a different code path for either.
  if (looksLikeHls && !video.canPlayType('application/vnd.apple.mpegurl') && Hls.isSupported()) {
    hls = new Hls()
    hls.loadSource(address)
    hls.attachMedia(video)
    hls.on(Hls.Events.ERROR, (_evt, data) => {
      if (!data.fatal) return
      if (data.type === Hls.ErrorTypes.NETWORK_ERROR) hls?.startLoad()
      else if (data.type === Hls.ErrorTypes.MEDIA_ERROR) hls?.recoverMediaError()
      else reconnect()
    })
  } else {
    video.src = address
  }
  video.play().catch(() => {})
}

// A dropped connection or a channel that's gone off air: wait a moment, then try again,
// same as the projector itself reconnecting rather than sitting on a frozen frame.
function reconnect() { stop(); retry = setTimeout(() => { if (current) play(current) }, 4000) }
video.addEventListener('error', reconnect)

listen<string>('play', (e) => play(e.payload))
call<string | null>('channel_current').then((a) => { if (a) play(a) })
