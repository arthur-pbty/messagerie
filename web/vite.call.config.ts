//! La page qui porte les appels de l'app Windows. Elle va dans l'app, jamais sur le site.

import { defineConfig } from 'vite';

export default defineConfig({
  root: 'src/call',
  base: './',
  publicDir: false,
  build: { outDir: '../../../target/windows/call', emptyOutDir: true, target: 'chrome120', modulePreload: false },
});
