// Builds the listening program and puts it where Tauri expects it. Pass --universal on a Mac for one app that runs on Intel and Apple chips.
import { execFileSync, execSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import path from 'node:path'

const host = execSync('rustc -vV').toString().match(/host: (\S+)/)[1]
const target = process.env.CARGO_TARGET_DIR ?? 'target'
const ext = process.platform === 'win32' ? '.exe' : ''
mkdirSync('src-tauri/binaries', { recursive: true })
const build = (t) => {
  execFileSync('cargo', ['build', '--release', '-p', 'lectern-listen', ...(t ? ['--target', t] : [])], { stdio: 'inherit' })
  return path.join(target, t ?? '', 'release', `lectern-listen${ext}`)
}
if (process.argv.includes('--universal')) {
  const both = ['aarch64-apple-darwin', 'x86_64-apple-darwin'].map((t) => { const f = build(t); copyFileSync(f, `src-tauri/binaries/lectern-listen-${t}`); return f })
  execFileSync('lipo', ['-create', ...both, '-output', 'src-tauri/binaries/lectern-listen-universal-apple-darwin'])
} else copyFileSync(build(), `src-tauri/binaries/lectern-listen-${host}${ext}`)
console.log('Listening program ready')
