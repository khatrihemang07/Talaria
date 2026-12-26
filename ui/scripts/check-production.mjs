// Builds production and fails if anything of the Sandbox is in it.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ui = fileURLToPath(new URL('..', import.meta.url));
// Sample data, the dev server's path, and text that only the sample screens contain.
const MARKERS = [
  'data:font',
  'Northwind',
  'Kestrel',
  'Priya',
  '/call',
  'Why it matches',
  'Use for new applications',
];

execFileSync('pnpm', ['exec', 'vite', 'build'], { cwd: ui, stdio: 'inherit' });

const files = (dir) =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });

const found = files(join(ui, 'dist')).flatMap((path) => {
  const text = readFileSync(path, 'utf8');
  return MARKERS.filter((m) => text.includes(m)).map((m) => `${path}: ${m}`);
});

if (found.length) {
  console.error(`Sandbox content in the production build:\n${found.join('\n')}`);
  process.exit(1);
}
console.log('check-production: ok');
