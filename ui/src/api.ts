import { convertFileSrc, invoke } from '@tauri-apps/api/core'

export type Verse = { book: number; chapter: number; verse: number; text: string }
export type Version = { code: string; name: string; language: string; notice: string }
export type Book = { id: number; name: string; hausa: string; chapters: number }
export type Reference = { book: number; chapter: number; verse: number | null; verse_end: number | null }
export type Slide = { body: string; body2: string | null; label: string; label2: string | null; image: string | null }
export type Kind = 'scripture' | 'song' | 'image' | 'text'
export type Deck = { kind: Kind; title: string; slides: Slide[]; index: number; source: any }
export type Screen = 'show' | 'clear' | 'black' | 'logo'
export type Timer = { ends: number; label: string }
export type Cue = { reference: Reference; label: string }
export type Live = { preview: Deck | null; live: Deck | null; screen: Screen; revision: number; notice: string | null; timer: Timer | null; recent: Cue[]; queue: Cue[] }
export type Background = { kind: 'color'; color: string } | { kind: 'gradient'; from: string; to: string; angle: number } | { kind: 'image'; path: string; dim: number }
export type Transition = { kind: 'cut' | 'fade' | 'slide'; ms: number }
export type Theme = { id: string; name: string; background: Background; font: string; text: string; accent: string; align: string; position: string; maxSize: number; shadow: boolean; transition: Transition; builtIn: boolean }
export type Logo = { path: string | null; watermark: boolean; corner: string; size: number; opacity: number }
export type Frame = { revision: number; screen: Screen; kind: Kind; slide: Slide | null; next: Slide | null; title: string; position: number; total: number; theme: Theme; logo: Logo; notice: string | null; timer: Timer | null }
export type Settings = { version: string; secondVersion: string | null; bilingual: boolean; theme: string; songTheme: string; customThemes: Theme[]; logo: Logo; autoLive: boolean; projector: string | null; stage: string | null; microphone: string | null; hausaSpeech: boolean; setupDone: boolean; uiZoom: number; requireSongCredit: boolean; channelHistory: string[]; favoriteChannels: Channel[]; paneWidths: Record<string, number> }
export type Song = { id: number; title: string; number: string | null; book: string | null; language: string; author: string | null; copyright: string | null; lyrics: string }
export type Item = { id: number; label?: string | null; leader?: string | null; minutes?: number | null; note?: string | null } & (
  | { kind: 'scripture'; query: string } | { kind: 'song'; song: number; title: string; number: string | null } | { kind: 'image'; title: string; path: string; credit: string | null }
  | { kind: 'slides'; title: string; paths: string[] }
  | { kind: 'text'; title: string; body: string } | { kind: 'heading'; title: string } | { kind: 'part'; title: string; slot: string | null })
export type Service = { id: string; title: string; date: string | null; start: string | null; template: boolean; items: Item[]; next_id: number }
export type Summary = { id: string; title: string; date: string | null; template: boolean; items: number }
export type ObsStatus = { state: 'off' | 'connecting' | 'on' | 'failed'; message: string | null; scenes: string[]; scene: string | null; streaming: boolean; recording: boolean }
export type StreamSettings = { words: boolean; port: number; network: boolean; key: string; position: string; size: number; panel: number; second: boolean; scripture: boolean; songs: boolean; control: boolean; obs: { host: string; port: number; password: string }; rules: { on: boolean; scripture: string | null; song: string | null; other: string | null; nothing: string | null } }
export type StreamView = { settings: StreamSettings; hasPassword: boolean; address: string; noNetwork: boolean; viewers: number | null; problem: string | null; obs: ObsStatus }
export type Display = { name: string; width: number; height: number; main: boolean }
export type Outputs = { displays: Display[]; projector: boolean; stage: boolean; web: boolean; channel: boolean }
export type Channel = { name: string; url: string; logo: string | null; group: string | null }
export type Opened = { kind: 'channels'; channels: Channel[] } | { kind: 'playing' }
export type Source = { kind: 'url'; address: string } | { kind: 'camera'; device: string }
export type Boot = { versions: Version[]; books: Book[]; settings: Settings; themes: Theme[]; service: Service; live: Live; outputs: Outputs; speechReady: boolean; hausaReady: boolean }
export type Found = { kind: 'reference'; reference: Reference; label: string; verses: Verse[]; missing: boolean } | { kind: 'words'; hits: (Verse & { label: string })[] }
export type Picture = { url: string; thumbnail: string | null; title: string | null; creator: string | null; license: string | null; license_version: string | null }

export const call = <T = void>(name: string, args?: Record<string, unknown>) => invoke<T>(name, args)
export const fileUrl = (p: string) => convertFileSrc(p)
