import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { defineConfig } from 'vitest/config';
import pkg from './package.json' with { type: 'json' };

export default defineConfig(({ command, mode }) => {
  // The dev server, the tests and `--mode sandbox` are the Sandbox; a plain build is production.
  const sandbox = command === 'serve' || mode === 'sandbox';
  return {
    define: { __SANDBOX__: JSON.stringify(sandbox), __VERSION__: JSON.stringify(pkg.version) },
    plugins: [svelte(), svelteTesting()],
    clearScreen: false,
    server: {
      host: '127.0.0.1',
      port: 47831,
      strictPort: true,
      // The sandbox dev server, which speaks the same API as the app.
      proxy: { '/call': 'http://127.0.0.1:47832' },
    },
    build: {
      target: ['safari15', 'chrome111'],
      sourcemap: false,
      // An inlined font is a data: URL, which the content security policy refuses.
      assetsInlineLimit: (file) => (file.endsWith('.woff2') ? false : undefined),
      outDir: sandbox ? 'dist-sandbox' : 'dist',
    },
    test: {
      environment: 'jsdom',
      include: ['src/**/*.test.ts'],
      setupFiles: ['src/test/setup.ts'],
      // Measured on the 8 GB Mac: more workers gain little and make it swap (docs/building.md).
      pool: 'threads',
      maxWorkers: 4,
      // Only a hang should reach it: on a busy Mac a sound test takes several times its usual time.
      testTimeout: 30_000,
    },
  };
});
