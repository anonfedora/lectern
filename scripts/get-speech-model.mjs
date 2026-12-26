// Downloads an offline speech model (Apache 2.0).
//   npm run speech-model   English, 310 MB download, 71 MB kept
//   npm run hausa-voice    Hausa and English, 290 MB download, 365 MB kept
import { mkdir, writeFile, copyFile, readdir, rm } from 'node:fs/promises'
import { execFileSync } from 'node:child_process'
import path from 'node:path'

const hausa = process.argv.includes('--hausa')
const releases = 'https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models'
const name = hausa ? 'sherpa-onnx-omnilingual-asr-1600-languages-300M-ctc-int8-2025-11-12' : 'sherpa-onnx-streaming-zipformer-en-2023-06-26'
const out = path.resolve(hausa ? '.speech-model-hausa' : '.speech-model'), tmp = `${out}-download`
const get = async (file, to) => {
  const r = await fetch(`${releases}/${file}`)
  if (!r.ok) throw new Error(`Download failed: ${r.status} ${file}`)
  await writeFile(to, Buffer.from(await r.arrayBuffer()))
}
await mkdir(tmp, { recursive: true })
await mkdir(out, { recursive: true })
console.log(`Downloading the ${hausa ? 'Hausa and English' : 'English'} speech model…`)
await get(`${name}.tar.bz2`, path.join(tmp, 'model.tar.bz2'))
execFileSync('tar', ['-xjf', 'model.tar.bz2'], { cwd: tmp, stdio: 'inherit' })
for (const f of await readdir(path.join(tmp, name))) if (f.endsWith('.int8.onnx') || f === 'tokens.txt' || f === 'LICENSE') await copyFile(path.join(tmp, name, f), path.join(out, f))
if (hausa) await get('silero_vad.onnx', path.join(out, 'silero_vad.onnx')) // finds the pauses
else await copyFile('crates/listen/assets/bpe.vocab', path.join(out, 'bpe.vocab')) // leans towards Bible book names
await rm(tmp, { recursive: true, force: true })
console.log(`Ready in ${path.basename(out)}`)
