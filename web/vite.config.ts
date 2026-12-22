import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';
import { APP_NAME } from './src/lib/app.ts';
import { text } from './src/lib/messages.ts';

const server = process.env.MESSAGERIE_LISTEN ?? '127.0.0.1:8080';

export default defineConfig({
  plugins: [
    svelte(),
    {
      name: 'textes-de-la-page',
      transformIndexHtml: (html) =>
        html.replace('%APP_NAME%', APP_NAME).replace('%NO_SCRIPT%', text.noScript),
    },
  ],
  server: { proxy: { '/v1': `http://${server}` } },
});
