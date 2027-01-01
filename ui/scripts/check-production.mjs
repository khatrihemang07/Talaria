// Builds production and fails if anything of the Sandbox is in it, or a real module's screens are not.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ui = fileURLToPath(new URL('..', import.meta.url));
// Sample data, and text that only the sample screens contain.
const MARKERS = [
  'data:font',
  'Northwind',
  'Kestrel',
  'Priya',
  'Why it matches',
  'Use for new applications',
  // The fake engine's, which only the dev page and the tests have.
  'Fernlight',
  'Maple Residency',
];

// Words only a real module's own screens hold. Without them the engine would offer a module that
// shows nothing. Each module in src/modules/real.ts has one here.
const REAL = {
  mail: 'What should it say?',
  apply: 'Nothing is opened until you start it.',
  resume: 'Say what to change',
  money: 'Largest first. Stop any time: what you placed stays.',
};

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

// The dev page is served by `vite` and never built.
for (const path of files(join(ui, 'dist'))) if (path.endsWith('dev.html')) found.push(path);

if (found.length) {
  console.error(`Sandbox content in the production build:\n${found.join('\n')}`);
  process.exit(1);
}
const scripts = files(join(ui, 'dist'))
  .filter((path) => path.endsWith('.js'))
  .map((path) => readFileSync(path, 'utf8'))
  .join('\n');
const listed = readFileSync(join(ui, 'src/modules/real.ts'), 'utf8').match(
  /real: UiModule\[\] = \[([^\]]*)\]/,
)[1];
const modules = listed
  .split(',')
  .map((name) => name.trim())
  .filter(Boolean);
const missing = modules.filter((id) => !REAL[id] || !scripts.includes(REAL[id]));
if (missing.length) {
  console.error(`No screens in the production build for: ${missing.join(', ')}`);
  process.exit(1);
}
console.log(`check-production: ok, with ${modules.join(', ')}`);
