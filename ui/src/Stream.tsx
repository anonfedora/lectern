import { useEffect, useState } from 'react'
import { call, type ObsStatus, type StreamSettings, type StreamView } from './api'
import type { Ctx } from './App'
import { Field, Switch } from './bits'

export function Stream({ run, say, obs }: Ctx & { obs: ObsStatus }) {
  const [v, setV] = useState<StreamView>()
  const [password, setPassword] = useState('')
  const load = () => run(call<StreamView>('stream_get')).then((x) => x && setV(x))
  useEffect(() => { load(); const t = setInterval(() => call<StreamView>('stream_get').then((x) => setV((o) => o && { ...o, viewers: x.viewers, problem: x.problem, address: x.address, noNetwork: x.noNetwork }), () => {}), 2000); return () => clearInterval(t) }, [])
  if (!v) return <main className="page" />
  const s = v.settings
  const save = (p: Partial<StreamSettings>, pw?: string) => {
    const settings = { ...s, ...p }
    setV({ ...v, settings })
    return run(call<StreamView>('stream_save', { settings, password: pw ?? null })).then((x) => { if (x) setV(x); else load() })
  }
  const rule = (label: string, k: keyof StreamSettings['rules'] & ('scripture' | 'song' | 'other' | 'nothing')) => {
    const now = s.rules[k]
    const names = now && !obs.scenes.includes(now) ? [now, ...obs.scenes] : obs.scenes
    return <Field label={label}><select value={now ?? ''} onChange={(e) => save({ rules: { ...s.rules, [k]: e.target.value || null } })}><option value="">Leave as it is</option>{names.map((n) => <option key={n}>{n}</option>)}</select></Field>
  }
  const full = s.position === 'full'
  return (
    <main className="page stream">
      <section>
        <h2>Words on the stream</h2>
        <Switch label="Send words to OBS" hint="Verses and hymns appear over the camera picture." on={s.words} set={(words) => save({ words })} />
        {v.problem && <p className="warn">{v.problem}</p>}
        {s.words && !v.problem && <>
          <div className="addr"><Field label="Address for OBS"><input readOnly value={v.address} onFocus={(e) => e.target.select()} /></Field><button onClick={() => navigator.clipboard.writeText(v.address).then(() => say('Address copied'), () => say('Select the address and copy it yourself', true))}>Copy</button></div>
          <p className={v.viewers ? 'good' : 'quiet'}>{v.viewers ? 'OBS has the page open.' : 'In OBS: Sources, +, Browser. Paste the address, set width 1920 and height 1080.'}</p>
          {v.noNetwork && <p className="warn">This computer isn’t on a network. Connect it to the same network as the OBS computer.</p>}
        </>}
        <Switch label="OBS is on another computer" hint="Both must be on the same network. The address then contains a key, so share it only with your team." on={s.network} set={(network) => save({ network })} />
        <Field label="Port"><input type="number" min={1024} max={65535} defaultValue={s.port} key={s.port} onBlur={(e) => Number(e.target.value) !== s.port && save({ port: Number(e.target.value) || 0 })} /></Field>
      </section>
      <section>
        <h2>How it looks</h2>
        <div className={`lower ${s.position}`} aria-hidden="true"><span>Camera</span><p style={{ background: full ? 'none' : `rgba(8,8,8,${s.panel / 100})`, fontSize: full ? '1.25em' : `${s.size / 5}em` }}>The LORD is my shepherd; I shall not want.<small>Psalm 23:1 (KJV)</small></p></div>
        <Field label="Place"><select value={s.position} onChange={(e) => save({ position: e.target.value })}><option value="bottom">Bottom of the picture</option><option value="top">Top of the picture</option><option value="full">Whole picture, same as the projector</option></select></Field>
        {!full && <><Field label={`Largest letters ${s.size}%`}><input type="range" min={3} max={8} step={0.5} value={s.size} onChange={(e) => save({ size: Number(e.target.value) })} /></Field>
          <Field label={`Dark panel ${s.panel}%`} hint="At 0 the letters get a shadow instead."><input type="range" min={0} max={100} step={4} value={s.panel} onChange={(e) => save({ panel: Number(e.target.value) })} /></Field>
          <Switch label="Show the second language too" on={s.second} set={(second) => save({ second })} /></>}
        <Switch label="Bible verses" on={s.scripture} set={(scripture) => save({ scripture })} />
        <Switch label="Hymns and songs" hint="Turn off songs you don’t have permission to stream." on={s.songs} set={(songs) => save({ songs })} />
      </section>
      <section>
        <h2>Change scenes in OBS</h2>
        <Switch label="Connect to OBS" on={s.control} set={(control) => save({ control })} />
        {s.control && <>
          <p className={obs.state === 'on' ? 'good' : obs.state === 'failed' ? 'warn' : 'quiet'}>{obs.state === 'on' ? `Connected. Now showing “${obs.scene}”.` : obs.message ?? 'Looking for OBS'}</p>
          <form onSubmit={(e) => { e.preventDefault(); save({}, password).then(() => setPassword('')) }}><Field label="OBS password" hint="In OBS: Tools, WebSocket Server Settings, Show Connect Info."><input type="password" autoComplete="off" placeholder={v.hasPassword ? 'Saved' : ''} value={password} onChange={(e) => setPassword(e.target.value)} /></Field>{password && <button className="show">Save password</button>}</form>
          <div className="cols"><Field label="OBS computer"><input defaultValue={s.obs.host} key={s.obs.host} onBlur={(e) => e.target.value.trim() !== s.obs.host && save({ obs: { ...s.obs, host: e.target.value.trim() || '127.0.0.1' } })} /></Field><Field label="OBS port"><input type="number" defaultValue={s.obs.port} key={s.obs.port} onBlur={(e) => Number(e.target.value) !== s.obs.port && save({ obs: { ...s.obs, port: Number(e.target.value) || 4455 } })} /></Field></div>
          {obs.state === 'on' && <><h3>Go to a scene now</h3><div className="scenes">{obs.scenes.map((n) => <button key={n} aria-pressed={n === obs.scene} onClick={() => call('stream_scene', { name: n })}>{n}</button>)}</div></>}
          <Switch label="Change scenes by themselves" hint="Only when the kind of thing on screen changes. In between, OBS is yours." on={s.rules.on} set={(on) => save({ rules: { ...s.rules, on } })} />
          {s.rules.on && <>{rule('When a verse is on screen', 'scripture')}{rule('When a hymn is on screen', 'song')}{rule('When a picture or notice is on screen', 'other')}{rule('When nothing is on screen', 'nothing')}</>}
        </>}
      </section>
    </main>
  )
}
