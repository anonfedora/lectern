import { useState } from 'react'
import { open as pick } from '@tauri-apps/plugin-dialog'
import { call, type Background, type Deck, type Theme, type Transition } from './api'
import type { Ctx } from './App'
import { Divider, Field, frameOf, Modal, Monitor, Switch, usePaneWidth } from './bits'

const verse: Deck = { kind: 'scripture', title: '', index: 0, source: null, slides: [{ body: 'Your word is a lamp to my feet and a light to my path.', label: 'Psalm 119:105 (BSB)', body2: null, label2: null, image: null }] }
const hymn: Deck = { ...verse, kind: 'song', slides: [{ ...verse.slides[0], label: 'Verse 1', body: 'Amazing grace! how sweet the sound,\nThat saved a wretch like me!\nI once was lost, but now am found,\nWas blind, but now I see.' }] }
const image = () => pick({ title: 'Choose a picture', filters: [{ name: 'Pictures', extensions: ['png', 'jpg', 'jpeg', 'webp', 'svg'] }] })
const logoFile = () => pick({ title: 'Choose a logo', filters: [{ name: 'Pictures and videos', extensions: ['png', 'jpg', 'jpeg', 'webp', 'svg', 'mp4', 'webm', 'mov', 'm4v'] }] })

export function Look({ boot, settings, live, save, run }: Ctx) {
  const [forSongs, setForSongs] = useState(false)
  const [picking, setPicking] = useState(false)
  const id = forSongs ? settings.songTheme : settings.theme
  const theme = boot.themes.find((t) => t.id === id) ?? boot.themes[0]
  const choose = (t: string) => save(forSongs ? { songTheme: t } : { theme: t })
  const kind = forSongs ? 'song' : 'scripture'
  const sample = live.live?.kind === kind ? live.live : forSongs ? hymn : verse
  const as = (t: Theme, d: Deck) => ({ ...frameOf(d, 'show', boot.themes, settings), theme: t })

  // Built-in themes stay as they are. Changing one makes the church's own copy.
  const change = (p: Partial<Theme>) => {
    const own = theme.builtIn ? { ...theme, id: `own-${Date.now()}`, name: `${theme.name}, ours`, builtIn: false } : theme
    const next = { ...own, ...p }
    save({ customThemes: [...settings.customThemes.filter((t) => t.id !== next.id), next], ...(forSongs ? { songTheme: next.id } : { theme: next.id }) })
  }
  const remove = () => save({ customThemes: settings.customThemes.filter((t) => t.id !== theme.id), theme: settings.theme === theme.id ? 'evening' : settings.theme, songTheme: settings.songTheme === theme.id ? 'hymnboard' : settings.songTheme })
  const b = theme.background
  const bg = (k: string) => {
    if (k === 'image') { image().then(async (f) => { if (typeof f === 'string') { const path = await run(call<string>('media_add', { path: f })); if (path) change({ background: { kind: 'image', path, dim: 40 } }) } }); return }
    change({ background: k === 'color' ? { kind: 'color', color: b.kind === 'gradient' ? b.from : '#1d2a5c' } : { kind: 'gradient', from: b.kind === 'color' ? b.color : '#1d2a5c', to: '#4b2350', angle: 160 } })
  }
  const setBg = (p: object) => change({ background: { ...b, ...p } as Background })
  const logo = settings.logo
  const setLogo = (p: Partial<typeof logo>) => save({ logo: { ...logo, ...p } })
  const form = usePaneWidth(settings, save, 'look.form', 380, 300, 560, 'left')
  return (
    <main className="page look" style={{ gridTemplateColumns: `minmax(0, 1fr) 6px ${form.width}px` }}>
      <section>
        <div className="tabs" role="tablist"><button role="tab" aria-selected={!forSongs} onClick={() => setForSongs(false)}>For scripture</button><button role="tab" aria-selected={forSongs} onClick={() => setForSongs(true)}>For songs</button></div>
        <Monitor label="How it will look" frame={as(theme, sample)} />
        <button className="wide" onClick={() => setPicking(true)}>Choose a theme — currently {theme.name}</button>
        <Modal open={picking} onClose={() => setPicking(false)} title={`Choose a look for ${forSongs ? 'songs' : 'scripture'}`}>
          <ul className="themes">{boot.themes.map((t) => <li key={t.id}><button aria-pressed={t.id === theme.id} onClick={() => { choose(t.id); setPicking(false) }}><Monitor label="" frame={{ ...as(t, forSongs ? hymn : verse), logo: { ...logo, watermark: false } }} />{t.name}</button></li>)}</ul>
        </Modal>
      </section>
      <Divider handle={form.handle} />
      <section className="form">
        <h2>{theme.name}</h2>
        {!theme.builtIn && <Field label="Name"><input value={theme.name} onChange={(e) => change({ name: e.target.value })} /></Field>}
        <div className="cols">
          <Field label="Background"><select value={b.kind} onChange={(e) => bg(e.target.value)}><option value="color">One colour</option><option value="gradient">Two colours</option><option value="image">Picture</option></select></Field>
          <Field label="Lettering"><select value={theme.font} onChange={(e) => change({ font: e.target.value })}><option value="serif">Gentium (book)</option><option value="sans">Fira Sans (plain)</option></select></Field>
        </div>
        <div className="cols three">
          {b.kind === 'color' && <Field label="Colour"><input type="color" value={b.color} onChange={(e) => setBg({ color: e.target.value })} /></Field>}
          {b.kind === 'gradient' && <><Field label="Top"><input type="color" value={b.from} onChange={(e) => setBg({ from: e.target.value })} /></Field><Field label="Bottom"><input type="color" value={b.to} onChange={(e) => setBg({ to: e.target.value })} /></Field></>}
          {b.kind === 'image' && <Field label={`Darken picture ${b.dim}%`}><input type="range" min={0} max={85} value={b.dim} onChange={(e) => setBg({ dim: Number(e.target.value) })} /></Field>}
          <Field label="Words"><input type="color" value={theme.text} onChange={(e) => change({ text: e.target.value })} /></Field>
          <Field label="Reference"><input type="color" value={theme.accent} onChange={(e) => change({ accent: e.target.value })} /></Field>
        </div>
        <Field label={`Largest letters ${theme.maxSize}%`} hint="Long verses shrink to fit by themselves."><input type="range" min={5} max={14} step={0.5} value={theme.maxSize} onChange={(e) => change({ maxSize: Number(e.target.value) })} /></Field>
        <div className="cols">
          <Field label="Line up"><select value={theme.align} onChange={(e) => change({ align: e.target.value })}><option value="center">Centre</option><option value="left">Left</option></select></Field>
          <Field label="Place on screen"><select value={theme.position} onChange={(e) => change({ position: e.target.value })}><option value="top">Top</option><option value="middle">Middle</option><option value="bottom">Bottom</option></select></Field>
        </div>
        <Switch label="Shadow behind words" on={theme.shadow} set={(shadow) => change({ shadow })} />
        <div className="cols">
          <Field label="Change by"><select value={theme.transition.kind} onChange={(e) => change({ transition: { ...theme.transition, kind: e.target.value as Transition['kind'] } })}>
            <option value="fade">Fade</option>
            <option value="slide">Slide</option>
            <option value="cut">Cut (no animation)</option>
          </select></Field>
          {theme.transition.kind !== 'cut' && <Field label={`Speed ${theme.transition.ms}ms`}><input type="range" min={100} max={800} step={20} value={theme.transition.ms} onChange={(e) => change({ transition: { ...theme.transition, ms: Number(e.target.value) } })} /></Field>}
        </div>
        {!theme.builtIn && <button className="del" onClick={remove}>Delete this look</button>}
        <h2>Church logo</h2>
        <div className="row">
          <button onClick={async () => { const f = await logoFile(); if (typeof f === 'string') { const path = await run(call<string>('logo_add', { path: f })); if (path) setLogo({ path, watermark: true }) } }}>{logo.path ? 'Change logo' : 'Choose logo'}</button>
          {logo.path && <button className="del" onClick={() => setLogo({ path: null, watermark: false })}>Remove logo</button>}
        </div>
        {logo.path && <>
          <Switch label="Show in the corner of every slide" on={logo.watermark} set={(watermark) => setLogo({ watermark })} />
          {/\.(mp4|webm|mov|m4v)$/i.test(logo.path) && <p className="quiet">A video logo loops quietly in the corner. It isn't shown by the Logo button's full screen yet - only a picture is.</p>}
          <Field label="Corner"><select value={logo.corner} onChange={(e) => setLogo({ corner: e.target.value })}><option value="tl">Top left</option><option value="tr">Top right</option><option value="bl">Bottom left</option><option value="br">Bottom right</option></select></Field>
          <div className="cols"><Field label={`Size ${logo.size}%`}><input type="range" min={5} max={25} value={logo.size} onChange={(e) => setLogo({ size: Number(e.target.value) })} /></Field>
            <Field label={`Strength ${logo.opacity}%`}><input type="range" min={10} max={100} step={5} value={logo.opacity} onChange={(e) => setLogo({ opacity: Number(e.target.value) })} /></Field></div>
        </>}
      </section>
    </main>
  )
}
