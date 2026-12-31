import { useEffect, useRef, useState } from 'react'
import { open as pick } from '@tauri-apps/plugin-dialog'
import { call, type Channel, type Found, type Opened, type Picture, type Reference, type Song, type Verse } from './api'
import type { Ctx, Heard } from './App'
import { Field, Icon, Modal } from './bits'

const ref = (v: Verse): Reference => ({ book: v.book, chapter: v.chapter, verse: v.verse, verse_end: null })

export function Scripture({ boot, settings, live, save, run, add, heard }: Ctx & { heard?: Heard }) {
  const [text, setText] = useState('')
  const [found, setFound] = useState<Found>()
  const list = useRef<HTMLOListElement>(null)
  const version = settings.version
  const hausa = boot.versions.find((v) => v.code === version)?.language === 'Hausa'
  const bookName = (id: number) => { const b = boot.books[id - 1]; return hausa ? b.hausa : b.name }

  // As soon as what's typed is a real verse, it is already waiting under "Ready".
  useEffect(() => {
    if (!text.trim()) { setFound(undefined); return }
    let stale = false
    const t = setTimeout(async () => {
      const f = await run(call<Found>('find', { version, text }))
      if (stale || !f) return
      setFound(f)
      if (f.kind === 'reference' && !f.missing) run(call('show_scripture', { version, reference: f.reference, live: false }))
    }, 60)
    return () => { stale = true; clearTimeout(t) }
  }, [text, version])
  useEffect(() => { if (heard) { setText(''); setFound(undefined) } }, [heard])

  // With an empty box, the list follows whatever scripture is ready or on screen.
  const src = live.preview?.kind === 'scripture' ? live.preview : live.live?.kind === 'scripture' ? live.live : null
  const [chapter, setChapter] = useState<Verse[]>([])
  const key = src ? `${src.source.version}/${src.source.book}/${src.source.chapter}` : ''
  useEffect(() => { if (src) run(call<Verse[]>('chapter', { version: src.source.version, book: src.source.book, chapter: src.source.chapter })).then((v) => v && setChapter(v)); else setChapter([]) }, [key])

  const words = found?.kind === 'words'
  const missing = found?.kind === 'reference' && found.missing
  const same = (d: typeof live.live) => d?.kind === 'scripture' && d.source.book === src?.source.book && d.source.chapter === src?.source.chapter && d.source.version === src?.source.version
  const liveAt = same(live.live) ? live.live!.index : -1
  const readyAt = same(live.preview) ? live.preview!.index : -1
  useEffect(() => { list.current?.children[liveAt >= 0 && readyAt < 0 ? liveAt : readyAt]?.scrollIntoView({ block: 'center' }) }, [readyAt, liveAt, key, chapter])

  const jump = (book: number, ch: number) => { setText(''); run(call('show_scripture', { version, reference: { book, chapter: ch, verse: null, verse_end: null }, live: false })) }
  const cur = src?.source
  return <>
    <div className="search">
      <Icon name="search" />
      <input id="find" autoComplete="off" spellCheck={false} aria-label="Find a verse" placeholder="John 3:16, or words you remember" value={text} onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') { setText(''); e.currentTarget.blur() }
          if (e.key === 'Enter' && found?.kind === 'reference' && !found.missing) { run(call('show_scripture', { version, reference: found.reference, live: true })); setText(''); e.currentTarget.blur() }
          if (e.key === 'Enter' && found?.kind === 'words' && found.hits[0]) { run(call('show_scripture', { version, reference: ref(found.hits[0]), live: false })); setText('') }
        }} />
      <kbd>/</kbd>
    </div>
    <div className="opts">
      <div className="versions" role="group" aria-label="Translation">{boot.versions.map((v) => <button key={v.code} aria-pressed={v.code === version} title={v.name} onClick={() => run(call('use_version', { code: v.code }))}>{v.code}</button>)}</div>
      <label className="both"><input type="checkbox" checked={settings.bilingual} onChange={(e) => save({ bilingual: e.target.checked, secondVersion: settings.secondVersion ?? 'HAU' })} />Also show</label>
      <select aria-label="Second translation" value={settings.secondVersion ?? ''} onChange={(e) => save({ secondVersion: e.target.value, bilingual: true })}>{boot.versions.map((v) => <option key={v.code} value={v.code}>{v.code} ({v.language})</option>)}</select>
    </div>
    {!words && <div className="place">
      <select aria-label="Book" value={cur?.book ?? ''} onChange={(e) => jump(Number(e.target.value), 1)}><option value="" disabled>Choose a book</option>{boot.books.map((b) => <option key={b.id} value={b.id}>{bookName(b.id)}</option>)}</select>
      {cur && <select aria-label="Chapter" value={cur.chapter} onChange={(e) => jump(cur.book, Number(e.target.value))}>{Array.from({ length: boot.books[cur.book - 1].chapters }, (_, i) => <option key={i} value={i + 1}>{i + 1}</option>)}</select>}
      {src && <button className="addb" onClick={() => add({ kind: 'scripture', query: `${boot.books[cur.book - 1].name} ${cur.chapter}:${chapter[src.index]?.verse ?? 1}` })}><Icon name="plus" />Add to service</button>}
    </div>}
    {missing && <p className="empty">{found.label} isn’t in the {version} text. Check the number, or choose another translation.</p>}
    {words && (found.hits.length === 0 ? <p className="empty">No verse has all those words in {version}. Try fewer words.</p> :
      <ol className="verses hits">{found.hits.map((h) => <li key={h.label}><button onClick={() => { run(call('show_scripture', { version, reference: ref(h), live: false })); setText('') }}><b>{h.label}</b><span>{h.text}</span></button></li>)}</ol>)}
    {!words && !missing && (chapter.length ?
      <ol className="verses" ref={list}>{chapter.map((v, i) => <li key={v.verse} className={i === liveAt && live.screen === 'show' ? 'islive' : i === readyAt ? 'isready' : ''}>
        <button onClick={() => run(call('show_scripture', { version: cur.version, reference: ref(v), live: false }))} onDoubleClick={() => run(call('show_scripture', { version: cur.version, reference: ref(v), live: true }))}><b>{v.verse}</b><span>{v.text}</span></button>
        <button aria-label={`Queue verse ${v.verse}`} title="Add to queue" onClick={() => run(call('queue_add', { reference: ref(v) }))}><Icon name="plus" /></button>
      </li>)}</ol> :
      <p className="empty">Type a reference such as “jn 3 16” and it’s ready. Press Enter to put it on screen.</p>)}
    <div className="recent-queue">
      <section className="recent">
        <h2>Recent</h2>
        {live.recent.length === 0 ? <p className="quiet">References you look at will appear here.</p> :
          <ul>{live.recent.map((c, i) => <li key={i}><button onClick={() => run(call('show_scripture', { version, reference: c.reference, live: false }))}>{c.label}</button></li>)}</ul>}
      </section>
      <section className="queue">
        <h2>Queue</h2>
        {live.queue.length === 0 ? <p className="quiet">The <Icon name="plus" /> next to a verse adds it here, to read in order.</p> :
          <ul>{live.queue.map((c, i) => <li key={i}>
            <button onClick={() => run(call('queue_use', { index: i }))}>{c.label}</button>
            <button aria-label={`Remove ${c.label} from the queue`} onClick={() => call('queue_remove', { index: i })}><Icon name="close" /></button>
          </li>)}</ul>}
      </section>
    </div>
  </>
}

const blank: Song = { id: 0, title: '', number: null, book: null, language: 'English', author: null, copyright: null, lyrics: '' }

const LANGUAGES = ['English', 'Hausa', 'Yoruba', 'Igbo', 'Other']

export function Songs({ run, add, say, live }: Ctx) {
  const [text, setText] = useState('')
  const [lang, setLang] = useState('')
  const [songs, setSongs] = useState<Song[]>()
  const [counts, setCounts] = useState<[string, number][]>()
  const [edit, setEdit] = useState<Song>()
  const [online, setOnline] = useState(false)
  const [onlineText, setOnlineText] = useState('')
  const [onlineResults, setOnlineResults] = useState<Song[]>()
  const [onlineBusy, setOnlineBusy] = useState(false)
  const [retidying, setRetidying] = useState(false)
  const load = () => run(call<Song[]>('songs_search', { text, language: lang })).then((s) => s && setSongs(s))
  const loadCounts = () => run(call<[string, number][]>('songs_counts')).then((c) => c && setCounts(c))
  useEffect(() => { const t = setTimeout(load, 60); return () => clearTimeout(t) }, [text, lang])
  useEffect(() => { loadCounts() }, [])
  const total = counts?.reduce((a, [, n]) => a + n, 0) ?? 0
  const countOf = (l: string) => counts?.find(([x]) => x === l)?.[1] ?? 0
  const searchOnline = async () => { setOnlineBusy(true); const r = await run(call<Song[]>('hymns_search_online', { text: onlineText })); setOnlineBusy(false); if (r) setOnlineResults(r) }
  useEffect(() => { if (online && onlineResults === undefined) searchOnline() }, [online])
  const importOnline = async (song: Song) => { const id = await run(call<number>('song_save', { song })); if (id) { say(`“${song.title}” added to your songs`); load(); loadCounts() } }
  const bring = async (language: string) => {
    const files = await pick({ multiple: true, title: 'Choose song files' })
    if (!files?.length) return
    const r = await run(call<[number, number, string[]]>('songs_import', { files, language }))
    if (!r) return
    const [added, dup, bad] = r
    const parts = [`${added} ${added === 1 ? 'song' : 'songs'} added`]
    if (dup) parts.push(`${dup} already had it, skipped`)
    if (bad.length) parts.push(`couldn’t read ${bad.length}: ${bad.slice(0, 3).join(', ')}`)
    say(parts.join('. '))
    load()
    loadCounts()
  }
  const retidyAll = async () => {
    setRetidying(true)
    const n = await run(call<number>('songs_retidy'))
    setRetidying(false)
    if (n !== undefined) { say(`${n} ${n === 1 ? 'song' : 'songs'} tidied`); load() }
  }
  const [sheetGenre, setSheetGenre] = useState('')
  const [sheetBusy, setSheetBusy] = useState(false)
  const bringSheet = async () => {
    const files = await pick({ multiple: true, title: 'Choose a spreadsheet', filters: [{ name: 'Spreadsheets', extensions: ['csv', 'xlsx', 'xls'] }] })
    if (!files?.length) return
    setSheetBusy(true)
    const r = await run(call<[number, number, number]>('songs_import_sheet', { files, genre: sheetGenre }))
    setSheetBusy(false)
    if (!r) return
    const [added, dup, skipped] = r
    const parts = [`${added} ${added === 1 ? 'song' : 'songs'} added`]
    if (dup) parts.push(`${dup} already had it, skipped`)
    if (skipped) parts.push(`${skipped} row${skipped === 1 ? '' : 's'} skipped (genre didn’t match, or no title/lyrics)`)
    say(parts.join('. '))
    load()
    loadCounts()
  }
  const [matched, setMatched] = useState<Song[]>()
  const [matching, setMatching] = useState(false)
  const findToRemove = async () => {
    const files = await pick({ multiple: true, title: 'Choose the file(s) you imported before' })
    if (!files?.length) return
    setMatching(true)
    const r = await run(call<Song[]>('songs_match_files', { files, genre: sheetGenre }))
    setMatching(false)
    if (r) setMatched(r)
  }
  const confirmRemove = async () => {
    if (!matched?.length) return
    const n = await run(call<number>('songs_delete_many', { ids: matched.map((s) => s.id) }))
    setMatched(undefined)
    if (n !== undefined) { say(`${n} ${n === 1 ? 'song' : 'songs'} removed`); load(); loadCounts() }
  }
  const set = (p: Partial<Song>) => setEdit((e) => e && { ...e, ...p })
  if (edit) return (
    <form className="form" onSubmit={async (e) => { e.preventDefault(); const id = await run(call<number>('song_save', { song: edit })); if (id) { say('Song saved'); setEdit(undefined); load(); loadCounts() } }}>
      <div className="cols"><Field label="Title"><input required value={edit.title} onChange={(e) => set({ title: e.target.value })} /></Field><Field label="Author"><input value={edit.author ?? ''} onChange={(e) => set({ author: e.target.value || null })} /></Field></div>
      <div className="cols three"><Field label="Hymn number"><input value={edit.number ?? ''} onChange={(e) => set({ number: e.target.value || null })} /></Field>
        <Field label="Hymn book"><input value={edit.book ?? ''} onChange={(e) => set({ book: e.target.value || null })} /></Field>
        <Field label="Language"><select value={edit.language} onChange={(e) => set({ language: e.target.value })}>{LANGUAGES.map((l) => <option key={l}>{l}</option>)}</select></Field></div>
      <Field label="Copyright" hint="Who owns the words, and whether you have permission to show them. Shown nowhere but here."><input value={edit.copyright ?? ''} onChange={(e) => set({ copyright: e.target.value || null })} /></Field>
      <Field label="Words" hint="Leave an empty line between slides. Write [Chorus] on its own line to name a part, however you write it — Tidy will straighten it out."><textarea rows={14} value={edit.lyrics} onChange={(e) => set({ lyrics: e.target.value })} /></Field>
      <div className="row"><button type="button" onClick={async () => { const t = await run(call<string>('song_tidy', { lyrics: edit.lyrics })); if (t !== undefined) set({ lyrics: t }) }}>Tidy formatting</button></div>
      <div className="row"><button className="show">Save song</button><button type="button" onClick={() => setEdit(undefined)}>Cancel</button>
        {edit.id > 0 && <button type="button" className="del" onClick={async () => { await run(call('song_delete', { id: edit.id })); setEdit(undefined); say('Song deleted'); load(); loadCounts() }}>Delete song</button>}</div>
    </form>
  )
  const deck = live.preview?.kind === 'song' ? live.preview : null
  return <>
    <div className="search"><Icon name="search" /><input aria-label="Find a song" placeholder="Hymn number, title or any line" value={text} onChange={(e) => setText(e.target.value)} />
      <select aria-label="Language" value={lang} onChange={(e) => setLang(e.target.value)}>
        <option value="">All languages ({total})</option>
        {LANGUAGES.map((l) => <option key={l} value={l}>{l} ({countOf(l)})</option>)}
      </select></div>
    <div className="opts"><button onClick={() => setEdit(blank)}><Icon name="plus" />New song</button><button onClick={() => bring('English')}>Import English songs</button><button onClick={() => bring('Hausa')}>Import Hausa songs</button><button onClick={() => setOnline(true)}>Search free hymns online</button><button disabled={retidying} onClick={retidyAll}>{retidying ? 'Tidying' : 'Tidy all songs'}</button></div>
    <form className="web" onSubmit={(e) => { e.preventDefault(); bringSheet() }}>
      <Field label="Import from a spreadsheet (CSV or XLSX)" hint="Matches Title, Artist, Lyrics, Language and Genre columns by name, in any order. Leave Genre blank to import every row.">
        <input placeholder="Genre to keep, e.g. Gospel — optional" value={sheetGenre} onChange={(e) => setSheetGenre(e.target.value)} /></Field>
      <button disabled={sheetBusy}>{sheetBusy ? 'Choosing a file' : 'Choose file'}</button>
    </form>
    <div className="row"><p className="quiet grow">Changed your mind about a file you brought in before (spreadsheet or song files)? Find what it added, to remove just that.</p>
      <button disabled={matching} onClick={findToRemove}>{matching ? 'Looking' : 'Remove songs from a file'}</button></div>
    <Modal open={!!matched} onClose={() => setMatched(undefined)} title="Remove these songs?">
      {matched && (matched.length === 0 ? <p className="empty">None of that file's songs are in your library - nothing to remove.</p> : <>
        <p className="quiet">These {matched.length} {matched.length === 1 ? 'song matches' : 'songs match'} something already in your library, and will be permanently removed:</p>
        <ul className="songs">{matched.map((s) => <li key={s.id}><div className="about">{s.title}<small>{s.language}</small></div></li>)}</ul>
        <div className="row"><button className="del" onClick={confirmRemove}>Remove {matched.length}</button><button type="button" onClick={() => setMatched(undefined)}>Cancel</button></div>
      </>)}
    </Modal>
    <Modal open={online} onClose={() => setOnline(false)} title="Search free hymns online">
      <p className="quiet">Public domain and openly licensed only, each one already credited. From the Open Hymnal Database.</p>
      <form className="search" onSubmit={(e) => { e.preventDefault(); searchOnline() }}>
        <Icon name="search" /><input aria-label="Search free hymns" placeholder="Title, author or a line of words" value={onlineText} onChange={(e) => setOnlineText(e.target.value)} /><button>{onlineBusy ? 'Searching' : 'Search'}</button>
      </form>
      {onlineResults && (onlineResults.length === 0 ? <p className="empty">No match. Try fewer or different words.</p> :
        <ul className="songs">{onlineResults.map((s, i) => <li key={i}>
          <div className="about">{s.title}<small>{[s.author, s.copyright].filter(Boolean).join(' — ')}</small></div>
          <button aria-label={`Add ${s.title}`} onClick={() => importOnline(s)}><Icon name="plus" /></button></li>)}</ul>)}
    </Modal>
    {songs && songs.length === 300 && (lang ? countOf(lang) : total) > 300 && <p className="quiet">Showing the first 300 of {lang ? countOf(lang) : total} - search to narrow it down.</p>}
    <div className="split">
      {songs && (songs.length === 0 ? <p className="empty">{text ? 'No song matches. Try the first line.' : lang ? `No ${lang} songs yet.` : 'No songs yet. Import a folder of songs, or write one.'}</p> :
        <ul className="songs">{songs.map((s) => <li key={s.id} className={deck?.source.song === s.id ? 'isready' : ''}>
          <button onClick={() => run(call('show_song', { id: s.id, live: false }))} onDoubleClick={() => run(call('show_song', { id: s.id, live: true }))}>{s.number && <b>{s.number}</b>}<span>{s.title}<small>{[s.language, s.book].filter(Boolean).join(', ')}</small></span></button>
          <button aria-label={`Edit ${s.title}`} onClick={() => setEdit(s)}><Icon name="edit" /></button>
          <button aria-label={`Add ${s.title} to service`} onClick={() => add({ kind: 'song', song: s.id, title: s.title, number: s.number })}><Icon name="plus" /></button></li>)}</ul>)}
      {deck && <ol className="slides">{deck.slides.map((s, i) => {
        const isLive = live.live?.source.song === deck.source.song && live.live?.index === i && live.screen === 'show'
        return <li key={i} className={isLive ? 'islive' : i === deck.index ? 'isready' : ''}><button onClick={() => live.live?.source.song === deck.source.song ? call('go', { index: i }) : call('preview_go', { index: i })} onDoubleClick={() => run(call('preview_go', { index: i }).then(() => call('take')))}><b>{s.label}</b><span>{s.body}</span></button></li>
      })}</ol>}
    </div>
  </>
}

const MOST_SHOWN = 300

export function Pictures({ run, add, say, outputs, settings }: Ctx) {
  const [text, setText] = useState('')
  const [hits, setHits] = useState<Picture[]>()
  const [busy, setBusy] = useState('')
  const [page, setPage] = useState('')
  const [chAddress, setChAddress] = useState('')
  const [chBusy, setChBusy] = useState(false)
  const [channels, setChannels] = useState<Channel[]>()
  const [filter, setFilter] = useState('')
  const [cameras, setCameras] = useState<MediaDeviceInfo[]>()
  const [camBusy, setCamBusy] = useState(false)
  const openCameraPicker = async () => {
    setCamBusy(true)
    try {
      const probe = await navigator.mediaDevices.getUserMedia({ video: true })
      probe.getTracks().forEach((t) => t.stop())
      setCameras((await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'videoinput'))
    } catch {
      say('Camera access was blocked. Allow it for Lectern in System Settings → Privacy → Camera, then try again.', true)
    }
    setCamBusy(false)
  }
  const playCamera = (d: MediaDeviceInfo, i: number) => run(call('channel_play_camera', { device: d.deviceId })).then(() => say(`Showing ${d.label || `Camera ${i + 1}`}`))
  const openChannel = async (address = chAddress) => {
    if (!address.trim()) return
    setChAddress(address)
    setChBusy(true)
    const r = await run(call<Opened>('channel_open', { address }))
    setChBusy(false)
    if (!r) return
    if (r.kind === 'channels') { setChannels(r.channels); setFilter('') } else { setChannels(undefined); say('Playing on the projector') }
  }
  const playChannel = (c: Channel) => run(call('channel_play', { address: c.url })).then(() => say(`Playing ${c.name}`))
  const shown = channels?.filter((c) => !filter.trim() || c.name.toLowerCase().includes(filter.toLowerCase()) || (c.group ?? '').toLowerCase().includes(filter.toLowerCase())).slice(0, MOST_SHOWN)
  const favored = (url: string) => settings.favoriteChannels.some((f) => f.url === url)
  const toggleFavorite = (c: Channel) => run(call('channel_favorite', { channel: c }))
  const channelRow = (c: Channel) => <li key={c.url}>
    <button onClick={() => playChannel(c)}>
      <span className="logo">{c.logo && <img src={c.logo} alt="" loading="lazy" onError={(e) => { e.currentTarget.style.visibility = 'hidden' }} />}</span>
      <span className="name">{c.name}{c.group && <small>{c.group}</small>}</span>
    </button>
    <button aria-label={favored(c.url) ? `Remove ${c.name} from favorites` : `Favorite ${c.name}`} aria-pressed={favored(c.url)} onClick={() => toggleFavorite(c)}><Icon name="star" /></button>
  </li>
  const own = async () => {
    const f = await pick({ title: 'Choose a picture', filters: [{ name: 'Pictures', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg'] }] })
    if (typeof f !== 'string') return
    const path = await run(call<string>('media_add', { path: f }))
    if (path) { const title = f.split(/[\\/]/).pop() ?? 'Picture'; add({ kind: 'image', title, path, credit: null }); run(call('show_image', { path, title, credit: null, live: false })) }
  }
  const [importing, setImporting] = useState(false)
  const importSlides = async () => {
    const files = await pick({ multiple: true, title: 'Choose each slide as a picture, in order', filters: [{ name: 'Pictures', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] })
    if (!files?.length) return
    setImporting(true)
    const sorted = [...files].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
    const first = sorted[0].split(/[\\/]/).pop() ?? 'Slides'
    const title = first.replace(/\.[^.]+$/, '').replace(/[\s_-]*\d+$/, '').trim() || 'Slides'
    const paths: string[] = []
    for (const f of sorted) { const p = await run(call<string>('media_add', { path: f })); if (p) paths.push(p) }
    setImporting(false)
    if (!paths.length) return
    add({ kind: 'slides', title, paths })
    run(call('show_slides', { paths, title, live: false }))
    say(`${paths.length} slides added, from PowerPoint, PDF or anything else exported as pictures`)
  }
  const use = async (p: Picture, put: boolean) => {
    setBusy(p.url)
    const path = await run(call<string>('picture_get', { url: p.url }))
    setBusy('')
    if (!path) return
    const title = p.title || text
    const credit = `${p.creator ? `Photo: ${p.creator}, ` : ''}${p.license === 'cc0' || p.license === 'pdm' ? 'public domain' : `CC ${p.license?.toUpperCase()} ${p.license_version ?? ''}`.trim()}`
    if (put) add({ kind: 'image', title, path, credit })
    run(call('show_image', { path, title, credit, live: false }))
  }
  return <>
    <form className="search" onSubmit={async (e) => { e.preventDefault(); if (!text.trim()) return; setBusy('search'); setHits(await run(call<Picture[]>('pictures_search', { text }))); setBusy('') }}>
      <Icon name="search" /><input aria-label="Search pictures" placeholder="Search free pictures, such as “Sea of Galilee”" value={text} onChange={(e) => setText(e.target.value)} /><button>{busy === 'search' ? 'Searching' : 'Search'}</button></form>
    <div className="opts"><button onClick={own}><Icon name="plus" />Picture from this computer</button><button disabled={importing} onClick={importSlides}><Icon name="plus" />{importing ? 'Importing slides' : 'Import a slide show'}</button></div>
    <p className="quiet">For PowerPoint, PDF, Keynote or anything else: export each slide as a picture first, then choose them all here.</p>
    <form className="web" onSubmit={(e) => { e.preventDefault(); run(call('web_show', { address: page })).then(() => say('Web page sent to the projector')) }}>
      <Field label="Show a web page"><input placeholder="biblica.com" value={page} onChange={(e) => setPage(e.target.value)} /></Field><button disabled={!page.trim()}>Show page on screen</button></form>
    {hits && (hits.length === 0 ? <p className="empty">No pictures found. Try simpler words.</p> :
      <ul className="pics">{hits.map((p) => <li key={p.url}><img src={p.thumbnail ?? p.url} alt={p.title ?? ''} loading="lazy" /><p>{p.title}</p><div className="row"><button disabled={!!busy} onClick={() => use(p, false)}>{busy === p.url ? 'Getting it' : 'Get ready'}</button><button aria-label={`Add ${p.title} to service`} disabled={!!busy} onClick={() => use(p, true)}><Icon name="plus" /></button></div></li>)}</ul>)}

    <form className="web" onSubmit={(e) => { e.preventDefault(); openChannel() }}>
      <Field label="Open a network stream" hint="A direct video or HLS address plays right away. A channel list (M3U) opens below to choose from.">
        <input placeholder="https://…m3u8, or a channel list" value={chAddress} onChange={(e) => setChAddress(e.target.value)} /></Field>
      <button disabled={chBusy || !chAddress.trim()}>{chBusy ? 'Opening' : 'Open'}</button>
    </form>
    {settings.channelHistory.length > 0 && <ul className="chips">
      {settings.channelHistory.map((a) => <li key={a}><button disabled={chBusy} title={a} onClick={() => openChannel(a)}>{a}</button></li>)}
    </ul>}
    {settings.favoriteChannels.length > 0 && <div className="favorites">
      <h2>Favorites</h2>
      <ul className="favs">{settings.favoriteChannels.map(channelRow)}</ul>
    </div>}
    <div className="opts"><button disabled={camBusy} onClick={openCameraPicker}><Icon name="plus" />{camBusy ? 'Looking for cameras' : 'Show a camera'}</button></div>
    {cameras && (cameras.length === 0 ? <p className="empty">No camera found. Check it's connected and try again.</p> :
      <ul className="chips">{cameras.map((d, i) => <li key={d.deviceId || i}><button onClick={() => playCamera(d, i)}>{d.label || `Camera ${i + 1}`}</button></li>)}</ul>)}
    {outputs.channel && <div className="row"><p className="quiet grow">Playing on the projector.</p><button onClick={() => call('channel_hide')}>Stop</button></div>}
    {channels && <>
      <div className="search"><Icon name="search" /><input aria-label="Filter channels" placeholder={`Filter ${channels.length} channels`} value={filter} onChange={(e) => setFilter(e.target.value)} /></div>
      {shown && shown.length === 0 ? <p className="empty">No channel matches that.</p> :
        <ul className="channels">{shown?.map(channelRow)}</ul>}
      {channels.length > MOST_SHOWN && <p className="quiet">Showing the first {MOST_SHOWN} of {channels.length} - type to narrow it down.</p>}
    </>}
  </>
}

export function Words({ run, add, live }: Ctx) {
  const [title, setTitle] = useState('')
  const [body, setBody] = useState('')
  const [after, setAfter] = useState('')
  const ok = body.trim().length > 0
  const showing = !!live.notice
  const seconds = after.trim() ? Math.max(1, Math.round(Number(after))) : null
  const show = () => run(call('notice_show', { text: body, seconds }))
  return (
    <form className="form" onSubmit={(e) => { e.preventDefault(); show() }}>
      <Field label="Words to show" hint="Shown live, it becomes a thin banner across the top of the screen — it never replaces what's already there."><textarea rows={8} value={body} onChange={(e) => setBody(e.target.value)} /></Field>
      <Field label="Hide after (seconds)" hint="Leave blank to stay until you press Hide."><input type="number" min={1} step={1} placeholder="Stays on" value={after} onChange={(e) => setAfter(e.target.value)} /></Field>
      <div className="row">
        <button className="show" type="submit" disabled={!ok || showing}>Show</button>
        <button type="button" disabled={!ok || !showing} onClick={show}>Update</button>
        <button type="button" disabled={!showing} onClick={() => call('notice_hide')}>Hide</button>
      </div>
      <Field label="Name" hint="Only used below, for planning it into a service."><input placeholder="Notices" value={title} onChange={(e) => setTitle(e.target.value)} /></Field>
      <div className="row"><button type="button" disabled={!ok} onClick={() => add({ kind: 'text', title: title || 'Notice', body })}>Add to service</button></div>
    </form>
  )
}

export function CountdownForm({ run, live }: Ctx) {
  const [minutes, setMinutes] = useState('10')
  const [label, setLabel] = useState('Starting in')
  const n = Number(minutes)
  const ok = Number.isFinite(n) && n > 0
  return (
    <form className="form" onSubmit={(e) => { e.preventDefault(); run(call('timer_start', { seconds: Math.round(n * 60), label })) }}>
      <h2>Countdown</h2>
      <div className="row">
        <Field label="Minutes"><input type="number" min="1" step="1" value={minutes} onChange={(e) => setMinutes(e.target.value)} /></Field>
        <Field label="Label"><input value={label} onChange={(e) => setLabel(e.target.value)} /></Field>
      </div>
      <p className="quiet">Counts down on the projector and stage screen, over whatever is already there, until you press Hide.</p>
      <div className="row"><button className="show" disabled={!ok}>{live.timer ? 'Restart' : 'Start'}</button>{live.timer && <button type="button" onClick={() => run(call('timer_hide'))}>Hide</button>}</div>
    </form>
  )
}
