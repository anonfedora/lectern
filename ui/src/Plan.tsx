import { useEffect, useRef, useState } from 'react'
import { open as pick, save as pickPlace } from '@tauri-apps/plugin-dialog'
import { call, type Found, type Item, type Service, type Song, type Summary } from './api'
import type { Ctx, NewItem } from './App'
import { Divider, Field, Icon, usePaneWidth } from './bits'

export const dayOf = (d: string | null, long = true) => d ? new Date(`${d}T12:00`).toLocaleDateString('en-GB', long ? { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' } : { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' }) : ''
const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
const nextSunday = () => { const d = new Date(); d.setDate(d.getDate() + ((7 - d.getDay()) % 7)); return iso(d) }

export const nameOf = (i: Item) => i.kind === 'scripture' ? i.query : i.title
export function timesOf(s: Service): string[] {
  const m = s.start?.match(/^(\d\d):(\d\d)$/)
  let at = m ? Number(m[1]) * 60 + Number(m[2]) : NaN
  return s.items.map((i) => { const t = at; at += i.minutes ?? 0; return isNaN(t) ? '' : `${((Math.floor(t / 60) + 11) % 12) + 1}:${String(t % 60).padStart(2, '0')} ${Math.floor(t / 60) % 24 < 12 ? 'am' : 'pm'}` })
}

export function Plan(c: Ctx & { openService: (s: Service) => void }) {
  const { service: s, setService, run, say, openService, settings, save } = c
  const shelf = usePaneWidth(settings, save, 'plan.shelf', 270, 200, 440, 'right')
  const [list, setList] = useState<Summary[]>([])
  const [making, setMaking] = useState(false)
  const [sure, setSure] = useState(false)
  const [gone, setGone] = useState<{ id: string; title: string }>()
  const [open, setOpen] = useState<number>()
  const load = () => run(call<Summary[]>('services_list')).then((l) => l && setList(l))
  useEffect(() => { load(); setSure(false); setOpen(undefined) }, [s.id])
  // The list shows titles and dates, so it follows edits to them.
  useEffect(() => { const t = setTimeout(load, 500); return () => clearTimeout(t) }, [s.title, s.date, s.template])

  const show = async (p: Promise<Service>, note?: string) => { setGone(undefined); const x = await run(p); if (x) { openService(x); if (note) say(note); load() } return x }
  const set = (p: Partial<Service>) => setService({ ...s, ...p })
  const edit = (id: number, p: Partial<Item>) => set({ items: s.items.map((i) => i.id === id ? { ...i, ...p } as Item : i) })
  const move = (n: number, by: number) => { const items = [...s.items]; const [x] = items.splice(n, 1); items.splice(n + by, 0, x); set({ items }) }
  const share = async () => {
    const to = await pickPlace({ title: 'Save this service as a file', defaultPath: `${(s.title || 'Service').replace(/[^\p{L}\p{N} ._-]/gu, '')}${s.date ? ` ${s.date}` : ''}.lectern`, filters: [{ name: 'Lectern service', extensions: ['lectern'] }] })
    if (to && (await run(call('service_export', { to }).then(() => true)))) say('Saved. Open it on any computer with Lectern.')
  }
  const bring = async () => {
    const from = await pick({ title: 'Open a service file', filters: [{ name: 'Lectern service', extensions: ['lectern'] }] })
    if (typeof from === 'string') show(call<Service>('service_import', { from }), 'Service added')
  }
  const times = timesOf(s)
  const total = s.items.reduce((a, i) => a + (i.minutes ?? 0), 0)
  const today = iso(new Date())
  const groups: [string, Summary[]][] = [['Coming up', list.filter((x) => !x.template && (!x.date || x.date >= today)).reverse()], ['Earlier', list.filter((x) => !x.template && x.date && x.date < today)], ['Templates', list.filter((x) => x.template)]]
  return (
    <main className="plan" style={{ gridTemplateColumns: `${shelf.width}px 6px minmax(0, 1fr)` }}>
      <aside className="shelf">
        <button className="show" onClick={() => setMaking(true)}><Icon name="plus" />New service</button>
        <button onClick={bring}>Open a service file</button>
        {gone && <p className="undo">“{gone.title}” deleted. <button onClick={() => { show(call<Service>('service_restore', { id: gone.id }), 'Brought back'); setGone(undefined) }}>Undo</button></p>}
        {groups.map(([t, l]) => l.length > 0 && <section key={t}><h2>{t}</h2><ul>{l.map((x) => <li key={x.id}><button aria-current={x.id === s.id ? 'true' : undefined} onClick={() => show(call<Service>('service_open', { id: x.id }))}><b>{x.title || 'No name'}</b><small>{[dayOf(x.date, false), `${x.items} ${x.items === 1 ? 'item' : 'items'}`].filter(Boolean).join(', ')}</small></button></li>)}</ul></section>)}
      </aside>
      <Divider handle={shelf.handle} />
      <section className="sheet">
        {making ? <Make list={list} close={() => setMaking(false)} make={async (a) => { if (await show(call<Service>('service_new', a), 'Service made')) setMaking(false) }} /> : <>
          {s.template && <p className="warn">You are changing a template. To plan a day, press New service and start from it.</p>}
          <div className="head">
            <Field label="Name"><input value={s.title} onChange={(e) => set({ title: e.target.value })} /></Field>
            {!s.template && <Field label="Day"><input type="date" value={s.date ?? ''} onChange={(e) => set({ date: e.target.value || null })} /></Field>}
            <Field label="Starts"><input type="time" value={s.start ?? ''} onChange={(e) => set({ start: e.target.value || null })} /></Field>
          </div>
          <p className="quiet">{[!s.template && (dayOf(s.date) || 'No day chosen yet'), !s.start && 'no start time', total > 0 && `${Math.floor(total / 60) ? `${Math.floor(total / 60)} h ` : ''}${total % 60} min planned`].filter(Boolean).join(', ')}</p>
          {s.items.length === 0 ? <p className="empty">Nothing planned yet. Add the first hymn, reading or part of the service below.</p> :
            <ol className="rows">{s.items.map((i, n) => <li key={i.id} className={i.kind}>
              <div className="line">
                {i.kind === 'heading' ? <input className="htitle" aria-label="Heading" value={i.title} onChange={(e) => edit(i.id, { title: e.target.value } as Partial<Item>)} /> : <>
                  <time>{times[n]}</time>
                  <button className="what" aria-expanded={open === i.id} onClick={() => setOpen(open === i.id ? undefined : i.id)}>{i.label && <small>{i.label}</small>}<span>{i.kind === 'song' && i.number ? `${i.number}. ` : ''}{nameOf(i)}</span>{i.kind === 'part' && i.slot && <small className="todo">{i.slot === 'song' ? 'Choose a hymn' : 'Choose a reading'}</small>}</button>
                  <input aria-label={`Who leads ${nameOf(i)}`} placeholder="Who" value={i.leader ?? ''} onChange={(e) => edit(i.id, { leader: e.target.value || null })} />
                  <input aria-label={`Minutes for ${nameOf(i)}`} type="number" min={0} max={600} placeholder="min" value={i.minutes ?? ''} onChange={(e) => edit(i.id, { minutes: e.target.value ? Math.max(0, Math.min(600, Math.round(Number(e.target.value)))) : null })} /></>}
                <button className="bare" aria-label={`Move ${nameOf(i)} up`} disabled={n === 0} onClick={() => move(n, -1)}><Icon name="up" /></button>
                <button className="bare" aria-label={`Move ${nameOf(i)} down`} disabled={n === s.items.length - 1} onClick={() => move(n, 1)}><Icon name="down" /></button>
                <button className="bare" aria-label={`Remove ${nameOf(i)}`} onClick={() => set({ items: s.items.filter((x) => x.id !== i.id) })}><Icon name="close" /></button>
              </div>
              {open === i.id && i.kind !== 'heading' && <div className="more">
                {i.kind === 'part' && <Field label="Name"><input value={i.title} onChange={(e) => edit(i.id, { title: e.target.value } as Partial<Item>)} /></Field>}
                {i.kind !== 'part' && <Field label="Called"><input placeholder="Opening hymn" value={i.label ?? ''} onChange={(e) => edit(i.id, { label: e.target.value || null })} /></Field>}
                <Field label="Note for the operator" hint="Only you see this. It isn’t printed."><input value={i.note ?? ''} onChange={(e) => edit(i.id, { note: e.target.value || null })} /></Field>
                {i.kind === 'part' && <Fill {...c} slot={i.slot} fill={(w) => { edit(i.id, { ...w, title: undefined, ...w, label: i.title, slot: undefined } as unknown as Partial<Item>); setOpen(undefined) }} />}
              </div>}
            </li>)}</ol>}
          <div className="adding"><Fill {...c} fill={(w) => c.add(w, true)} />
            <div className="row"><button onClick={() => c.add({ kind: 'part', title: 'Prayer', slot: null }, true)}><Icon name="plus" />Prayer or other part</button><button onClick={() => c.add({ kind: 'heading', title: 'Heading' }, true)}><Icon name="plus" />Heading</button></div></div>
          <footer>
            <button onClick={share}>Save as a file to share</button>
            <button onClick={() => run(call('service_print', { day: dayOf(s.date) }))}>Print or PDF</button>
            {!s.template && <button onClick={() => show(call<Service>('service_new', { from: s.id, title: `${s.title} template`, date: null, template: true }), 'Template made')}>Make a template from this</button>}
            {sure ? <><button className="del" onClick={async () => { const old = { id: s.id, title: s.title }; if (await show(call<Service>('service_delete', { id: s.id }))) setGone(old) }}>Yes, delete it</button><button onClick={() => setSure(false)}>Keep it</button></> : <button className="del" onClick={() => setSure(true)}>Delete</button>}
          </footer>
        </>}
      </section>
    </main>
  )
}

function Make({ list, make, close }: { list: Summary[]; make: (a: { from: string | null; title: string; date: string; template: boolean }) => void; close: () => void }) {
  const [from, setFrom] = useState((list.find((x) => x.id === 'template-sunday') ?? list.find((x) => x.template))?.id ?? '')
  const [title, setTitle] = useState('')
  const [date, setDate] = useState(nextSunday())
  const base = list.find((x) => x.id === from)
  return (
    <form className="form make" onSubmit={(e) => { e.preventDefault(); make({ from: from || null, title: title.trim() || base?.title || 'Service', date, template: false }) }}>
      <h2>New service</h2>
      <Field label="Start from"><select autoFocus value={from} onChange={(e) => setFrom(e.target.value)}><option value="">A blank page</option><optgroup label="Templates">{list.filter((x) => x.template).map((x) => <option key={x.id} value={x.id}>{x.title}</option>)}</optgroup><optgroup label="An earlier service">{list.filter((x) => !x.template).map((x) => <option key={x.id} value={x.id}>{x.title}{x.date ? `, ${dayOf(x.date, false)}` : ''}</option>)}</optgroup></select></Field>
      <Field label="Name"><input placeholder={base?.title ?? 'Service'} value={title} onChange={(e) => setTitle(e.target.value)} /></Field>
      <Field label="Day"><input required type="date" value={date} onChange={(e) => setDate(e.target.value)} /></Field>
      <div className="row"><button className="show">Make service</button><button type="button" onClick={close}>Cancel</button></div>
    </form>
  )
}

/** Finds a hymn or a reading, for a new line or an open place in a template. */
function Fill({ settings, run, slot, fill }: Ctx & { slot?: string | null; fill: (w: NewItem) => void }) {
  return <>
    {slot !== 'scripture' && <Hymn label={slot ? 'Choose the hymn' : 'Add a hymn or song'} run={run} pick={(s) => fill({ kind: 'song', song: s.id, title: s.title, number: s.number })} />}
    {slot !== 'song' && <Reading title={slot ? 'Choose the reading' : 'Add a Bible reading'} run={run} version={settings.version} pick={(query) => fill({ kind: 'scripture', query })} />}
  </>
}

function Hymn({ run, pick, label }: { label: string; run: Ctx['run']; pick: (s: Song) => void }) {
  const [text, setText] = useState('')
  const [hits, setHits] = useState<Song[]>([])
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => { if (!text.trim()) { setHits([]); return } const t = setTimeout(() => run(call<Song[]>('songs_search', { text })).then((s) => setHits(s?.slice(0, 7) ?? [])), 80); return () => clearTimeout(t) }, [text])
  const take = (s: Song) => { pick(s); setText('') }
  return (
    <div className="hunt" ref={box}><Field label={label}><input placeholder="Number, title or any line" value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && hits[0]) { e.preventDefault(); take(hits[0]) } if (e.key === 'Escape') setText('') }} /></Field>
      {text.trim() && <ul>{hits.length ? hits.map((s) => <li key={s.id}><button type="button" onClick={() => take(s)}>{s.number && <b>{s.number}</b>}<span>{s.title}</span><small>{s.language}</small></button></li>) : <li><p>No song matches. Add it under Service, Songs.</p></li>}</ul>}</div>
  )
}

function Reading({ run, version, pick, title }: { title: string; run: Ctx['run']; version: string; pick: (q: string) => void }) {
  const [text, setText] = useState('')
  const [label, setLabel] = useState('')
  useEffect(() => { setLabel(''); if (!text.trim()) return; const t = setTimeout(() => run(call<Found>('find', { version: 'KJV', text })).then((f) => setLabel(f?.kind === 'reference' ? f.missing ? '!' : f.label : '?')), 80); return () => clearTimeout(t) }, [text, version])
  const good = label && label !== '!' && label !== '?'
  return (
    <div className="hunt"><Field label={title}><input placeholder="Psalm 23:1-6, or Zabura 23:1-6" value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && good) { e.preventDefault(); pick(label); setText('') } }} /></Field>
      {text.trim() && label && <ul><li>{good ? <button type="button" onClick={() => { pick(label); setText('') }}><span>Add {label}</span></button> : <p>{label === '!' ? 'That verse doesn’t exist. Check the number.' : 'Type a book, chapter and verse.'}</p>}</li></ul>}</div>
  )
}
