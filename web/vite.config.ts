import { svelte } from '@sveltejs/vite-plugin-svelte';
import { glob, readFile, writeFile } from 'node:fs/promises';
import { promisify } from 'node:util';
import { brotliCompress, constants } from 'node:zlib';
import { defineConfig, type Plugin } from 'vite';
import { APP_NAME } from './src/lib/app.ts';
import { text } from './src/lib/messages.ts';

const server = process.env.MESSAGERIE_LISTEN ?? '127.0.0.1:8080';

const pageTexts: Plugin = {
  name: 'textes-de-la-page',
  transformIndexHtml: (html) =>
    html
      .replace('%APP_NAME%', APP_NAME)
      .replace('%NO_SCRIPT%', text.noScript)
      .replace('%OPENING%', text.opening),
};

/** Le serveur livre `fichier.br` à la place de `fichier`. Les polices sont déjà compressées. */
const compressed: Plugin = {
  name: 'fichiers-compresses',
  apply: 'build',
  async writeBundle({ dir }) {
    for await (const file of glob(`${dir}/**/*.{css,html,js,svg,wasm}`)) {
      // Le code compilé se compresse un peu mieux ainsi.
      const params = file.endsWith('.wasm') ? { [constants.BROTLI_PARAM_NPOSTFIX]: 1 } : {};
      await writeFile(`${file}.br`, await promisify(brotliCompress)(await readFile(file), { params }));
    }
  },
};

export default defineConfig({
  plugins: [svelte(), pageTexts, compressed],
  server: { proxy: { '/v1': `http://${server}` } },
});
