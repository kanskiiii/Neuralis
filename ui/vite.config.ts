import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'
// @ts-ignore
import { i18n, i18nMarkup } from './i18n.mjs'
export default defineConfig({
  plugins: [i18n, svelte({ preprocess: [i18nMarkup] })],
  publicDir: 'public',
  build: { target: 'chrome110', chunkSizeWarningLimit: 3000, assetsInlineLimit: 0 },
})
