// Downloads the open Bible texts, then builds src-tauri/resources/bible.db.
// Everything here is public domain or CC BY-SA. See NOTICES.md.
import { mkdir, writeFile, readFile, access, rm } from 'node:fs/promises'
import { execFileSync } from 'node:child_process'
import path from 'node:path'

const dir = path.resolve('.sources')
const RAW = 'https://raw.githubusercontent.com'
const files = {
  'KJV.json': `${RAW}/scrollmapper/bible_databases/master/formats/json/KJV.json`,
  'BSB.json': `${RAW}/scrollmapper/bible_databases/master/formats/json/BSB.json`,
  'ASV.json': `${RAW}/scrollmapper/bible_databases/master/formats/json/ASV.json`,
  'vref.txt': `${RAW}/BibleNLP/ebible/main/metadata/vref.txt`,
  'hau-hausa.txt': `${RAW}/BibleNLP/ebible/main/corpus/hau-hausa.txt`,
}

// A source answering 503 for a moment shouldn't fail the whole build.
async function fetchRetry(url, tries = 4) {
  for (let i = 0; ; i++) {
    const r = await fetch(url)
    if (r.ok || i === tries - 1) return r
    console.warn(`  answered ${r.status}, retrying…`)
    await new Promise((done) => setTimeout(done, 1000 * (i + 1)))
  }
}

await mkdir(dir, { recursive: true })
for (const [name, url] of Object.entries(files)) {
  const to = path.join(dir, name)
  if (await access(to).then(() => true, () => false)) continue
  console.log('Downloading', name)
  const r = await fetchRetry(url)
  if (!r.ok) throw new Error(`${name}: ${r.status}`)
  await writeFile(to, Buffer.from(await r.arrayBuffer()))
}

// First choice for Hausa: the publisher's complete file from eBible.org.
const usfm = path.join(dir, 'hausa_usfm')
const exists = (p) => access(p).then(() => true, () => false)
let complete = await exists(usfm)
if (!complete) {
  try {
    const r = await fetch('https://ebible.org/Scriptures/hausa_usfm.zip', { signal: AbortSignal.timeout(60_000) })
    if (!r.ok) throw new Error(String(r.status))
    const zip = path.join(dir, 'hausa_usfm.zip')
    await writeFile(zip, Buffer.from(await r.arrayBuffer()))
    await mkdir(usfm)
    if (process.platform === 'linux') execFileSync('unzip', ['-q', '-o', zip, '-d', usfm])
    else execFileSync('tar', ['-xf', zip, '-C', usfm])
    complete = true
    console.log('Hausa: complete text from eBible.org')
  } catch (e) {
    await rm(usfm, { recursive: true, force: true })
    console.warn('eBible.org not reachable, using the fallback Hausa copy (a few verses will be missing):', e.message)
  }
}

// Fallback. The Hausa file uses Hebrew chapter lengths, so verses that only exist in English
// numbering (Malachi 4, 1 Kings 4:21-34 …) are missing. A second copy of the same
// open translation fills them, but only in chapters where the two copies agree.
const gapsFile = path.join(dir, 'hau-gaps.json')
if (!complete && !(await exists(gapsFile))) {
  const kjv = JSON.parse(await readFile(path.join(dir, 'KJV.json'), 'utf8'))
  const bsb = JSON.parse(await readFile(path.join(dir, 'BSB.json'), 'utf8'))
  const vref = (await readFile(path.join(dir, 'vref.txt'), 'utf8')).split('\n')
  const text = (await readFile(path.join(dir, 'hau-hausa.txt'), 'utf8')).split('\n')
  const codes = [...new Set(vref.map((r) => r.split(' ')[0]))].slice(0, 66)
  const have = new Map()
  vref.forEach((r, i) => {
    const [c, cv] = r.split(' ')
    const b = codes.indexOf(c)
    if (b >= 0 && text[i]?.trim()) have.set(`${b + 1}:${cv.trim()}`, text[i].trim())
  })
  const hausa = { 1: 'farawa', 2: 'fitowa', 3: 'firistoci', 4: 'ƙidaya', 5: 'maimaitawarsharia', 9: '1samaila', 10: '2samaila', 11: '1sarakuna', 12: '2sarakuna', 13: '1tarihi', 14: '2tarihi', 16: 'nehemiya', 18: 'ayuba', 21: 'maiwaazi', 22: 'waƙarwaƙoƙi', 23: 'ishaya', 24: 'irmiya', 26: 'ezekiyel', 27: 'daniyel', 28: 'hosiya', 29: 'yowel', 32: 'yona', 33: 'mika', 34: 'nahum', 38: 'zakariya', 39: 'malaki', 44: 'ayyukanmanzanni', 47: '2korintiyawa' }
  const clean = (s) => s.replace(/\s*\d+[.:]\d+ .*$/s, '').replace(/\s+/g, ' ').trim()
  const letters = (s) => s.toLowerCase().replace(/[^\p{L}]/gu, '')
  const filled = [], left = []
  for (const [i, bk] of kjv.books.entries()) {
    for (const ch of bk.chapters) {
      const inBsb = new Set(bsb.books[i].chapters.find((c) => c.chapter === ch.chapter)?.verses.filter((v) => v.text.trim()).map((v) => v.verse))
      const missing = ch.verses.map((v) => v.verse).filter((v) => inBsb.has(v) && !have.has(`${i + 1}:${ch.chapter}:${v}`))
      if (!missing.length) continue
      let other = []
      if (hausa[i + 1]) {
        const u = `${RAW}/wldeh/bible-api/main/bibles/ha-bsrk/books/${encodeURIComponent(hausa[i + 1])}/chapters/${ch.chapter}.json`
        const r = await fetch(u)
        if (r.ok) other = (await r.json()).data
        else console.log('  no second copy:', bk.name, ch.chapter)
      }
      const shared = other.filter((v) => have.has(`${i + 1}:${ch.chapter}:${v.verse}`))
      const same = shared.filter((v) => letters(clean(v.text)) === letters(have.get(`${i + 1}:${ch.chapter}:${v.verse}`))).length
      const chapterMissing = shared.length === 0 && other.length > 0
      const trust = chapterMissing || (shared.length && same / shared.length >= 0.9)
      for (const v of missing) {
        const t = trust && other.find((o) => Number(o.verse) === v)
        if (t && clean(t.text)) filled.push({ book: i + 1, chapter: ch.chapter, verse: v, text: clean(t.text) })
        else left.push(`${bk.name} ${ch.chapter}:${v}${other.length ? ` (${same}/${shared.length} agree)` : ''}`)
      }
    }
  }
  await writeFile(gapsFile, JSON.stringify(filled, null, 1))
  console.log(`Hausa: filled ${filled.length} verses. Still missing ${left.length}:`, left.join('; '))
}

await mkdir('src-tauri/resources', { recursive: true })
execFileSync('cargo', ['run', '--release', '-p', 'lectern-core', '--bin', 'build-bibles', '--', dir, 'src-tauri/resources/bible.db'], { stdio: 'inherit' })
