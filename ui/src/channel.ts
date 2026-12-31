// The channel player: a plain <video>, full screen, fed whichever source the operator chose -
// a direct stream, one picked from a parsed channel list, or a local camera. Never touches the
// normal Scripture/Song/Image/Text pipeline; this window exists only while a channel plays.
import { listen } from '@tauri-apps/api/event'
import Hls from 'hls.js'
import { call, type Source } from './api'

document.body.style.cssText = 'margin:0;background:#000;cursor:none;overflow:hidden'
const video = document.getElementById('v') as HTMLVideoElement
video.style.cssText = 'position:fixed;inset:0;width:100vw;height:100vh;object-fit:contain;background:#000'

let hls: Hls | null = null
let stream: MediaStream | null = null
let current: Source | null = null
let retry: ReturnType<typeof setTimeout> | undefined

function stop() {
  clearTimeout(retry)
  retry = undefined
  if (hls) { hls.destroy(); hls = null }
  if (stream) { stream.getTracks().forEach((t) => t.stop()); stream = null }
}

function playUrl(address: string) {
  video.muted = false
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

// Always muted - the room's own sound system already carries audio; a camera's own
// microphone piped through here too would just echo.
async function playCamera(device: string) {
  video.muted = true
  try {
    stream = await navigator.mediaDevices.getUserMedia({ video: { deviceId: { exact: device } } })
  } catch {
    reconnect()
    return
  }
  video.srcObject = stream
  video.play().catch(() => {})
}

function play(source: Source) {
  stop()
  current = source
  video.removeAttribute('src')
  video.srcObject = null
  video.load()
  if (source.kind === 'camera') playCamera(source.device)
  else playUrl(source.address)
}

// A dropped connection, a channel that's gone off air, or an unplugged camera: wait a moment,
// then try again, same as the projector itself reconnecting rather than sitting on a frozen frame.
function reconnect() { stop(); retry = setTimeout(() => { if (current) play(current) }, 4000) }
video.addEventListener('error', reconnect)

listen<Source>('play', (e) => play(e.payload))
call<Source | null>('channel_current').then((s) => { if (s) play(s) })
