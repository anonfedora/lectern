import { call, type Found, type Item } from './api'
import type { Ctx } from './App'
import { Icon } from './bits'
import { dayOf } from './Plan'

/** The numerals on the card: a hymn number, or chapter and verse. */
function face(i: Item): { big: string; small: string } {
  if (i.kind === 'song') return { big: i.number || '', small: i.title }
  if (i.kind === 'scripture') { const m = i.query.match(/^(.*?)\s+(\d+(?::[\d–-]+)?)$/); return m ? { big: m[2], small: m[1] } : { big: '', small: i.query } }
  return { big: '', small: i.title }
}

export function Board({ service, settings, live, run, chosen, choose, setTab, plan }: Ctx & { setTab: (t: 'Scripture' | 'Songs') => void; plan: () => void }) {
  const open = async (i: Item, go: boolean) => {
    choose(i.id)
    if (i.kind === 'part') { if (i.slot) setTab(i.slot === 'song' ? 'Songs' : 'Scripture'); return }
    if (i.kind === 'song') return run(call('show_song', { id: i.song, live: go }))
    if (i.kind === 'image') return run(call('show_image', { path: i.path, title: i.title, credit: i.credit, live: go }))
    if (i.kind === 'slides') return run(call('show_slides', { paths: i.paths, title: i.title, live: go }))
    if (i.kind === 'text') return run(call('show_text', { title: i.title, body: i.body, live: go }))
    if (i.kind !== 'scripture') return
    const f = await run(call<Found>('find', { version: settings.version, text: i.query }))
    if (f?.kind === 'reference') await run(call('show_scripture', { version: settings.version, reference: f.reference, live: go }))
  }
  return (
    <aside className="board">
      <button className="boardtop" onClick={plan} title="Open the plan"><span><b>{service.title || 'No name'}</b>{service.date && <small>{dayOf(service.date, false)}</small>}</span><Icon name="edit" /></button>
      {service.items.length === 0 ? <p>Find a verse, song or picture, then press “Add to service”. Or press the name above to plan the whole service.</p> :
        <ol>{service.items.map((i) => {
          if (i.kind === 'heading') return <li key={i.id} className="group">{i.title}</li>
          const f = face(i)
          const isLive = i.id === chosen && (i.kind === 'text' ? !!live.notice : i.kind !== 'part' && !!live.live && live.screen === 'show' && live.live.title === live.preview?.title)
          return (
            <li key={i.id} className={`${i.kind === 'part' ? 'part' : ''} ${isLive ? 'islive' : i.id === chosen ? 'isready' : ''}`}>
              <button className="card" onClick={() => open(i, false)} onDoubleClick={() => open(i, true)} title={i.kind === 'part' ? '' : 'Click to get ready, double-click to show'}>
                {i.label && <small>{i.label}</small>}{f.big && <b>{f.big}</b>}<span>{f.small}</span>{i.kind === 'part' && i.slot && <small>{i.slot === 'song' ? 'Choose a hymn' : 'Choose a reading'}</small>}{i.note && <small className="memo">{i.note}</small>}
              </button>
            </li>
          )
        })}</ol>}
    </aside>
  )
}
