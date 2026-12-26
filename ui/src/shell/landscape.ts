/** Draws the low hills of the header band as plain data; Landscape.svelte turns it into SVG. */
export type Ridge = { d: string; tone: number; crest: number; hazed: boolean };
export type Scene = { ridges: Ridge[]; sun: { x: number; y: number; r: number } | null };

export type SceneInput = {
  width: number;
  height: number;
  /** Ridges stay under `low` as far as the words reach, then may climb to `high`. */
  low: number;
  high: number;
  from: number;
  phone: boolean;
  /** Where the words and buttons are; the sun keeps clear of them. */
  avoid?: Box[];
};

export type Box = { left: number; top: number; right: number; bottom: number };

/** Room left between the sun and anything on top of the scene. */
const CLEARANCE = 12;

/** Where the design puts the sun if that is free; else further right, else lower, else no sun. */
function place(
  at: { x: number; y: number; r: number },
  avoid: Box[],
  W: number,
  H: number,
): Scene['sun'] {
  const reach = at.r + CLEARANCE;
  const hit = (x: number, y: number) =>
    avoid.find(
      (b) => x + reach > b.left && x - reach < b.right && y + reach > b.top && y - reach < b.bottom,
    );
  let { x, y } = at;
  // A hair past each box: adding the reach and taking it off again can round back inside.
  const past = reach + 0.01;
  for (let box = hit(x, y); box; box = hit(x, y)) x = box.right + past;
  if (x + at.r <= W) return { x, y, r: at.r };
  x = at.x;
  for (let box = hit(x, y); box; box = hit(x, y)) y = box.bottom + past;
  return y + at.r <= H ? { x, y, r: at.r } : null;
}

const LAYERS = [
  { seed: 311, base: 0, step: 190 },
  { seed: 97, base: 0.18, step: 140 },
  { seed: 523, base: 0.38, step: 110 },
  { seed: 877, base: 0.6, step: 84 },
];

function random(seed: number) {
  let s = seed;
  return () => {
    s = (s * 16807) % 2147483647;
    return s / 2147483647;
  };
}

const smooth = (t: number) => {
  const c = Math.max(0, Math.min(1, t));
  return c * c * (3 - 2 * c);
};

export function scene(input: SceneInput): Scene {
  const { width: W, height: H, low, high, from, phone, avoid = [] } = input;
  const limit = (x: number) => low + (high - low) * smooth((x - from) / Math.max(200, W * 0.3));
  const f = (v: number) => v.toFixed(1);

  const ridges = LAYERS.map((layer, i): Ridge => {
    const next = random(layer.seed);
    const step = Math.max(40, Math.min(layer.step, W / (5 + i * 2)));
    const points: [number, number][] = [];
    for (let x = -step; x <= W + step * 2; x += step) {
      const lim = limit(x);
      const swell = 0.5 + 0.5 * Math.sin(x / (step * 1.55) + i * 2.3 + 1);
      points.push([x, lim + (H - lim) * (layer.base + (swell * 0.6 + next() * 0.4) * 0.3)]);
    }
    const [first] = points as [[number, number]];
    let d = `M${f(first[0])} ${f(first[1])}`;
    for (let j = 1; j < points.length - 1; j++) {
      const [px, py] = points[j]!;
      const [nx, ny] = points[j + 1]!;
      d += ` Q${f(px)} ${f(py)} ${f((px + nx) / 2)} ${f((py + ny) / 2)}`;
    }
    d += ` L${W + step * 3} ${H + 20} L${-step * 2} ${H + 20}Z`;
    return { d, tone: i + 1, crest: Math.min(...points.map((p) => p[1])), hazed: i < 3 };
  });

  const sun =
    phone && H < 150
      ? null
      : place({ x: W * (phone ? 0.79 : 0.7), y: high + 2, r: Math.min(22, H * 0.14) }, avoid, W, H);
  return { ridges, sun };
}

export type Light = 'dawn' | 'day' | 'dusk' | 'night';
export const LIGHTS: Light[] = ['dawn', 'day', 'dusk', 'night'];

/** The light for a time written as "10:20". */
export function lightAt(time: string): Light {
  const hour = Number.parseInt(time, 10);
  if (hour >= 5 && hour < 9) return 'dawn';
  if (hour >= 9 && hour < 17) return 'day';
  if (hour >= 17 && hour < 21) return 'dusk';
  return 'night';
}
