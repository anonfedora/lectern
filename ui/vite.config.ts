import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import { resolve } from 'node:path'

const at = (f: string) => resolve(import.meta.dirname, f)
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5183, strictPort: true },
  // Every page is separate, so the projector loads no React at all.
  build: { target: 'safari14', rollupOptions: { input: { operator: at('index.html'), output: at('output.html'), stage: at('stage.html'), channel: at('channel.html') } } },
})
