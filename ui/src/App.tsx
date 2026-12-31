import { useCallback, useEffect, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import { call, type Boot, type Item, type Live, type ObsStatus, type Outputs, type Reference, type Service, type Settings, type StreamView, type Version } from './api'
import { Countdown, Divider, frameOf, Icon, Monitor, usePaneWidth } from './bits'
import { Board } from './Board'
import { CountdownForm, Pictures, Scripture, Songs, Words } from './Find'
import { Look } from './Look'
import { Plan } from './Plan'
import { Setup } from './Setup'
import { Stream } from './Stream'

export type Listen = { state: 'off' | 'starting' | 'on' | 'restarting' | 'failed'; message?: string; device?: string }
export type Heard = { reference: Reference; label: string; live: boolean; sure: boolean; at: string }
export type Ctx = {
  boot: Boot; settings: Settings; live: Live; outputs: Outputs; service: Service; listening: Listen
  save: (s: Partial<Settings>) => void; setService: (s: Service) => void; add: (i: NewItem, end?: boolean) => void; chosen: number | undefined; choose: (id: number | undefined) => void; setVersions: (v: Version[]) => void
  setSpeechReady: (speechReady: boolean, hausaReady: boolean) => void
  run: <T>(p: Promise<T>) => Promise<T | undefined>; say: (m: string, bad?: boolean) => void
}
type DistributiveOmit<T, K extends keyof any> = T extends any ? Omit<T, K> : never
export type NewItem = DistributiveOmit<Item, 'id'>

const TABS = ['Scripture', 'Songs', 'Pictures', 'Words'] as const
type View = 'service' | 'plan' | 'look' | 'stream' | 'setup'

export function App() {
  const [boot, setBoot] = useState<Boot>()
  const [fatal, setFatal] = useState('')
  const [live, setLive] = useState<Live>()
  const [settings, setSettings] = useState<Settings>()
  const [outputs, setOutputs] = useState<Outputs>()
  const [service, putService] = useState<Service>()
  const [chosen, choose] = useState<number>()
  const [obs, setObs] = useState<ObsStatus>({ state: 'off', message: null, scenes: [], scene: null, streaming: false, recording: false })
  const [view, setView] = useState<View>('service')
  const [tab, setTab] = useState<(typeof TABS)[number]>('Scripture')
  const [listening, setListening] = useState<Listen>({ state: 'off' })
  const [words, setWords] = useState('')
  const [heard, setHeard] = useState<Heard[]>([])
  const [note, setNote] = useState<{ text: string; bad: boolean }>()
  const level = useRef<HTMLSpanElement>(null)

  useEffect(() => {
    call<Boot>('boot').then((b) => { setBoot(b); setLive(b.live); setSettings(b.settings); setOutputs(b.outputs); putService(b.service); if (!b.settings.setupDone) setView('setup') }, (e) => setFatal(String(e)))
    call<StreamView>('stream_get').then((v) => setObs(v.obs), () => {})
    const un = [
      listen<ObsStatus>('obs', (e) => setObs(e.payload)),
      listen<Live>('state', (e) => setLive(e.payload)), listen<Settings>('settings', (e) => setSettings(e.payload)), listen<Outputs>('outputs', (e) => setOutputs(e.payload)),
      listen<Listen>('listen', (e) => { setListening(e.payload); if (e.payload.state !== 'on') setWords('') }),
      listen<{ text: string }>('words', (e) => setWords(e.payload.text)),
      // The meter moves eight times a second, so it skips React.
      listen<number>('level', (e) => { if (level.current) level.current.style.transform = `scaleX(${Math.min(1, e.payload * 1.4)})` }),
      listen<Heard>('heard', (e) => { const r = e.payload.reference; setHeard((h) => {
        // "Romans 8" then "Romans 8:28" is one mention, not two.
        const more = h[0] && h[0].reference.book === r.book && h[0].reference.chapter === r.chapter && (h[0].reference.verse === null || h[0].reference.verse === r.verse)
        return [{ ...e.payload, at: new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }) }, ...(more ? h.slice(1) : h)].slice(0, 30)
      }); setTab('Scripture') }),
    ]
    return () => un.forEach((u) => u.then((f) => f()))
  }, [])

  // Opening a card in the service brings its tab forward, so its slides are there to click.
  const kind = live?.preview?.kind, title = live?.preview?.title
  useEffect(() => { if (kind === 'song') setTab('Songs'); if (kind === 'scripture') setTab('Scripture') }, [kind, title])

  const say = useCallback((text: string, bad = false) => setNote({ text, bad }), [])
  useEffect(() => { if (!note) return; const t = setTimeout(() => setNote(undefined), note.bad ? 7000 : 3500); return () => clearTimeout(t) }, [note])
  const run = useCallback(<T,>(p: Promise<T>) => p.catch((e) => { say(String(e), true); return undefined }), [say])
  const save = (s: Partial<Settings>) => {
    const next = { ...settings, ...s } as Settings
    setSettings(next)
    run(call<Boot['themes']>('settings_save', { settings: next }).then((themes) => setBoot((b) => b && { ...b, themes })))
  }
  const board = usePaneWidth(settings, save, 'desk.board', 248, 180, 420, 'right')
  const screens = usePaneWidth(settings, save, 'desk.screens', 380, 300, 620, 'left')

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'F11') { e.preventDefault(); call('toggle_fullscreen'); return }
      const t = e.target as HTMLElement
      const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) && !['checkbox', 'range', 'radio'].includes((t as HTMLInputElement).type)
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k' || (e.key === '/' && !typing)) { e.preventDefault(); setView('service'); setTab('Scripture'); setTimeout(() => (document.getElementById('find') as HTMLInputElement)?.select()); return }
      if (typing || e.metaKey || e.ctrlKey || e.altKey || view !== 'service') return
      const act: Record<string, () => void> = {
        ArrowRight: () => call('step', { by: 1 }), ArrowLeft: () => call('step', { by: -1 }), PageDown: () => call('step', { by: 1 }), PageUp: () => call('step', { by: -1 }),
        b: () => call('screen', { mode: 'black' }), c: () => call('screen', { mode: 'clear' }), l: () => call('screen', { mode: 'logo' }),
      }
      const a = act[e.key.length === 1 ? e.key.toLowerCase() : e.key]
      if (a) { e.preventDefault(); a() }
    }
    addEventListener('keydown', key)
    return () => removeEventListener('keydown', key)
  }, [view])

  if (fatal) return <main className="fatal"><h1>Lectern can’t open its library</h1><p>{fatal}</p><p>Run “npm run bibles”, then start Lectern again.</p></main>
  if (!boot || !live || !settings || !outputs || !service) return null

  const setService = (s: Service) => { putService(s); run(call('service_save', { service: s })) }
  const openService = (s: Service) => { putService(s); choose(undefined) }
  /** Fills an open place from the template when one is chosen, else goes in after the chosen card, else at the end. */
  const add = (i: NewItem, end = false) => {
    const n = end ? -1 : service.items.findIndex((x) => x.id === chosen)
    const at = service.items[n]
    if (at?.kind === 'part' && at.slot === i.kind) {
      const filled = { ...i, id: at.id, label: at.title, leader: at.leader, minutes: at.minutes, note: at.note } as Item
      setService({ ...service, items: service.items.map((x) => x.id === at.id ? filled : x) })
      return say(`${at.title} chosen`)
    }
    const id = service.next_id + 1
    const items = [...service.items]
    items.splice(n < 0 ? items.length : n + 1, 0, { ...i, id } as Item)
    setService({ ...service, items, next_id: id })
    if (!end) { choose(id); say('Added to the service') }
  }
  const ctx: Ctx = {
    boot, settings, live, outputs, service, listening, save, setService, run, say,
    setVersions: (versions) => setBoot({ ...boot, versions }),
    setSpeechReady: (speechReady, hausaReady) => setBoot({ ...boot, speechReady, hausaReady }),
    add, chosen, choose,
  }
  const on = listening.state === 'on'
  const busy = listening.state === 'starting' || listening.state === 'restarting'
  const status = {
    off: 'Not listening', starting: 'Getting ready to listen', on: words || (settings.hausaSpeech ? 'Listening. Say “Buɗe Yohanna sura uku aya goma sha shida”.' : 'Listening. Say “John chapter three, verse sixteen”.'),
    restarting: `Reconnecting. ${listening.message ?? ''}`, failed: listening.message || 'Listening stopped',
  }[listening.state]
  const liveNow = !!live.live && live.screen === 'show'

  return (
    <div className="app">
      <header className="bar">
        <nav aria-label="Main">
          {([['service', 'Service'], ['plan', 'Plan'], ['look', 'Look'], ['stream', 'Stream'], ['setup', 'Setup']] as const).map(([v, n]) => <button key={v} aria-current={view === v ? 'page' : undefined} onClick={() => setView(v)}>{n}</button>)}
        </nav>
        <div className={`ear ${listening.state}`}>
          <button className="earbtn" aria-pressed={on || busy} onClick={() => run(call(on || busy ? 'listen_stop' : 'listen_start'))}><Icon name="mic" />{on || busy ? 'Stop listening' : 'Listen'}</button>
          <p aria-live="off"><bdi>{status}</bdi></p>
          <span className="meter" aria-hidden="true"><span ref={level} /></span>
        </div>
        {(obs.streaming || obs.recording) && <p className="onair">{obs.streaming ? 'Streaming' : 'Recording'}</p>}
        <button className={`proj ${outputs.projector ? 'up' : ''}`} onClick={() => run(call(outputs.projector ? 'output_close' : 'output_open', outputs.projector ? { kind: 'projector' } : { kind: 'projector', display: settings.projector }))}>
          <Icon name="screen" />{outputs.projector ? 'Close projector' : 'Open projector'}
        </button>
      </header>

      {view === 'plan' && <Plan {...ctx} openService={openService} />}
      {view === 'stream' && <Stream {...ctx} obs={obs} />}
      {view === 'look' && <Look {...ctx} />}
      {view === 'setup' && <Setup {...ctx} done={() => { save({ setupDone: true }); setView('service') }} />}
      <div className="desk" hidden={view !== 'service'} style={{ gridTemplateColumns: `${board.width}px 6px minmax(0, 1fr) 6px ${screens.width}px` }}>
        <Board {...ctx} setTab={setTab} plan={() => setView('plan')} />
        <Divider handle={board.handle} />
        <main className="find">
          <div className="tabs" role="tablist">{TABS.map((t) => <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)}>{t}</button>)}</div>
          <div hidden={tab !== 'Scripture'} className="pane"><Scripture {...ctx} heard={heard[0]} /></div>
          {tab === 'Songs' && <div className="pane"><Songs {...ctx} /></div>}
          {tab === 'Pictures' && <div className="pane"><Pictures {...ctx} /></div>}
          {tab === 'Words' && <div className="pane"><Words {...ctx} /><CountdownForm {...ctx} /></div>}
        </main>
        <Divider handle={screens.handle} />
        <aside className="screens">
          <section className={`out ${liveNow ? 'live' : ''}`}>
            <h2><span className="tally">{outputs.web ? 'Web page on screen' : liveNow ? 'On screen' : { show: 'Nothing on screen', black: 'Screen is black', clear: 'Words hidden', logo: 'Logo showing' }[live.screen]}</span><span>{live.live?.title}</span></h2>
            {live.notice && <div className="notice-row"><span className="notice-chip grow">{live.notice}</span><button onClick={() => call('notice_hide')}>Hide</button></div>}
            {live.timer && <div className="notice-row"><span className="notice-chip grow">{live.timer.label}: <Countdown ends={live.timer.ends} /></span><button onClick={() => call('timer_hide')}>Hide</button></div>}
            <Monitor label={`On screen: ${live.live?.slides[live.live.index]?.body ?? 'nothing'}`} frame={frameOf(live.live, live.screen, boot.themes, settings, undefined, live.notice, live.timer)} />
            <div className="row">
              <button aria-label="Previous slide" onClick={() => call('step', { by: -1 })}><Icon name="left" /></button>
              <button className="grow" aria-pressed={live.screen === 'black'} onClick={() => call('screen', { mode: 'black' })}>Black<kbd>B</kbd></button>
              <button className="grow" aria-pressed={live.screen === 'clear'} onClick={() => call('screen', { mode: 'clear' })}>Clear<kbd>C</kbd></button>
              <button className="grow" aria-pressed={live.screen === 'logo'} disabled={!settings.logo.path} title={settings.logo.path ? '' : 'Add a logo in Look first'} onClick={() => call('screen', { mode: 'logo' })}>Logo<kbd>L</kbd></button>
              <button aria-label="Next slide" onClick={() => call('step', { by: 1 })}><Icon name="right" /></button>
            </div>
            {outputs.web && <button className="wide" onClick={() => call('web_hide')}>Close web page</button>}
            {outputs.channel && <button className="wide" onClick={() => call('channel_hide')}>Stop channel</button>}
          </section>
          <section className="out ready">
            <h2><span className="tally">Ready</span><span>{live.preview?.title}</span></h2>
            <Monitor label={`Ready: ${live.preview?.slides[live.preview.index]?.body ?? 'nothing'}`} frame={frameOf(live.preview, 'show', boot.themes, settings)} />
            <button className="show wide" disabled={!live.preview} onClick={() => run(call('take'))}>Show on screen</button>
          </section>
          <section className="heard">
            <h2>Heard</h2>
            <label className="auto"><input type="checkbox" checked={settings.autoLive} onChange={(e) => save({ autoLive: e.target.checked })} />Put heard verses straight on screen</label>
            {heard.length === 0 ? <p className="quiet">Verses the preacher mentions will appear here.</p> :
              <ul>{heard.map((h, i) => <li key={i}><button onClick={() => run(call('show_scripture', { version: settings.version, reference: h.reference, live: false }))}><b>{h.label}{!h.sure && <small>Heard in Hausa, please check</small>}</b><time>{h.at}</time></button></li>)}</ul>}
          </section>
        </aside>
      </div>
      <div className="note" role="status">{note && <p className={note.bad ? 'bad' : ''}>{note.text}</p>}</div>
    </div>
  )
}
