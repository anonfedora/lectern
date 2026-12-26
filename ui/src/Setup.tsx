import { useEffect, useState } from 'react'
import { open as pick } from '@tauri-apps/plugin-dialog'
import { call, type Version } from './api'
import type { Ctx } from './App'
import { Field, Switch } from './bits'

export function Setup({ boot, settings, outputs, listening, save, run, say, setVersions, done }: Ctx & { done: () => void }) {
  const [inputs, setInputs] = useState<string[]>([])
  const [busy, setBusy] = useState(false)
  useEffect(() => { run(call<{ names: string[] }>('inputs')).then((i) => i && setInputs(i.names)) }, [])
  const others = outputs.displays.filter((d) => !d.main)
  const show = (kind: 'projector' | 'stage', display: string) => {
    if (display === '') return run(call('output_close', { kind })).then(() => save({ [kind]: null }))
    return run(call('output_open', { kind, display })).then(() => save({ [kind]: display }))
  }
  const bring = async () => {
    const files = await pick({ multiple: true, title: 'Choose a Bible file', filters: [{ name: 'Bibles', extensions: ['xml', 'zip', 'usfm', 'sfm', 'osis', 'xmm'] }, { name: 'All files', extensions: ['*'] }] })
    if (!files?.length) return
    setBusy(true)
    const r = await run(call<[Version, number, Version[]]>('bible_import', { files }))
    setBusy(false)
    if (r) { setVersions(r[2]); say(`${r[0].name} added, ${r[1].toLocaleString()} verses`) }
  }
  return (
    <main className="page setup">
      <section>
        <h2>Screens</h2>
        {others.length === 0 && <p className="quiet">Only this screen is connected. Plug in the projector and it appears here. Until then, the projector opens as a window to practise with.</p>}
        <Field label="Projector"><select value={outputs.projector ? settings.projector ?? 'window' : ''} onChange={(e) => show('projector', e.target.value)}><option value="">Off</option>{others.length === 0 && <option value="window">Practice window</option>}{others.map((d) => <option key={d.name} value={d.name}>{d.name} ({d.width} × {d.height})</option>)}</select></Field>
        <Field label="Stage screen" hint="Large words, the next slide and a clock, for the preacher and choir."><select value={outputs.stage ? settings.stage ?? 'window' : ''} onChange={(e) => show('stage', e.target.value)}><option value="">Off</option>{others.length === 0 && <option value="window">Practice window</option>}{others.map((d) => <option key={d.name} value={d.name}>{d.name} ({d.width} × {d.height})</option>)}</select></Field>
      </section>
      <section>
        <h2>Listening</h2>
        <Field label="Language spoken" hint="Hausa is new and less exact. Verses heard in Hausa always wait under Ready for you to check."><select value={settings.hausaSpeech ? 'both' : 'english'} onChange={async (e) => { if (listening.state !== 'off') await run(call('listen_stop')); save({ hausaSpeech: e.target.value === 'both' }) }}><option value="english">English (quickest)</option><option value="both">Hausa and English</option></select></Field>
        {settings.hausaSpeech && !boot.hausaReady && <p className="warn">The Hausa speech model isn’t installed yet. Run “npm run hausa-voice” once, then restart Lectern.</p>}
        {!settings.hausaSpeech && !boot.speechReady && <p className="warn">The speech model isn’t installed yet. Run “npm run speech-model” once, then restart Lectern.</p>}
        <Field label="Listen to" hint="A cable from the mixer hears far better than a microphone in the room."><select value={settings.microphone ?? ''} onChange={(e) => save({ microphone: e.target.value || null })}><option value="">This computer’s usual input</option>{inputs.map((i) => <option key={i}>{i}</option>)}</select></Field>
        <button onClick={() => run(call(listening.state === 'on' ? 'listen_stop' : 'listen_start'))}>{listening.state === 'on' ? 'Stop the test' : 'Test it: say “Psalm twenty three, verse one”'}</button>
        <Switch label="Put heard verses straight on screen" hint="Off: they wait under Ready until you show them." on={settings.autoLive} set={(autoLive) => save({ autoLive })} />
        <p className="quiet">Sound is understood on this computer and never sent anywhere.</p>
      </section>
      <section>
        <h2>Interface</h2>
        <Field label="Text size" hint="Changes right away, and is remembered next time Lectern opens."><select value={settings.uiZoom} onChange={(e) => save({ uiZoom: Number(e.target.value) })}><option value={0.8}>Smaller</option><option value={0.9}>Small</option><option value={1}>Normal</option><option value={1.1}>Large</option><option value={1.25}>Larger</option><option value={1.5}>Largest</option></select></Field>
        <Switch label="A song can't go live without an author or a copyright note" hint="Keeps every song that reaches the church credited, every time." on={settings.requireSongCredit} set={(requireSongCredit) => save({ requireSongCredit })} />
      </section>
      <section>
        <h2>Bibles</h2>
        <ul className="bibles">{boot.versions.map((v, i) => <li key={v.code}><b>{v.code}</b><span>{v.name}<small>{v.language}. {v.notice}</small></span>{i >= 4 && <button onClick={() => run(call<Version[]>('bible_remove', { code: v.code })).then((x) => x && setVersions(x))}>Remove</button>}</li>)}</ul>
        <button disabled={busy} onClick={bring}>{busy ? 'Adding the Bible' : 'Import a Bible'}</button>
        <p className="quiet">Reads Zefania XML, OSIS XML, OpenSong and USFM. Check that you’re allowed to use a translation before importing it.</p>
      </section>
      <footer>{settings.setupDone ? null : <button className="show" onClick={done}>Start using Lectern</button>}</footer>
    </main>
  )
}
