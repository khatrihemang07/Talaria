/**
 * The interface served to a browser by the Mac itself: same-origin calls, a stream of changes and
 * pairing by cookie. Where there is no /hello this is the Sandbox's dev server instead.
 */
import { type DeviceInfo, httpTransport, type Transport } from './transport';

type Fetcher = (input: string, init?: RequestInit) => Promise<Response>;

/**
 * Calls that change nothing. Every other one is numbered, so that a method nobody has listed here
 * is still never run twice.
 */
const READS = [
  'engine_info',
  'modules_list',
  'settings_get',
  'module_settings_get',
  'home',
  'module_query',
  'activity_page',
  'devices_list',
];
const READ_WAIT = 10_000;
const CHANGE_WAIT = 30_000;
const RESEND_EVERY = 2000;
const SILENCE = 25_000;
const LONGEST_BACKOFF = 10_000;

const THEME_KEY = 'talaria.ownTheme';
const PAIRED_KEY = 'talaria.paired';
const DEFAULTS = {
  theme: 'system',
  scene: 'follow',
  sidebarWidth: 232,
  sidebarCollapsed: false,
  figuresCollapsed: false,
  figuresOrder: [],
  figuresHidden: [],
  menuBarIcon: false,
  openAtLogin: false,
};

const unreachable = { code: 'unreachable', message: 'Could not reach your Mac.' };
const unconfirmed = {
  code: 'unconfirmed',
  message: 'Your Mac did not confirm this. Check before trying again.',
};

const stored = (key: string): string | null => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};
const store = (key: string, value: string | null) => {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Without storage the theme follows the system.
  }
};

/** The secret of a pairing link, taken out of the address bar and history before anything else. */
function takeSecret(): string | null {
  const { pathname, hash } = window.location;
  if (pathname !== '/pair' || hash.length < 2) return null;
  window.history.replaceState(null, '', '/');
  return hash.slice(1);
}

const requestNumber = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) =>
    b.toString(16).padStart(2, '0'),
  ).join('');

export function browserTransport(
  fetcher: Fetcher = (input, init) => fetch(input, init),
): Transport {
  let secret = takeSecret();
  let failure: string | null = null;
  let authorised = true;
  let removed = false;
  let engineName: string | null = null;
  let settings: Record<string, unknown> = DEFAULTS;
  let dev: Transport | null = null;
  let found: Promise<void> | null = null;
  let changed: (() => void) | null = null;
  let stopStream: (() => void) | null = null;
  const checking = new Set<() => void>();
  const silent = new Set<() => void>();

  async function request(url: string, body: unknown, wait: number): Promise<unknown> {
    const abort = new AbortController();
    const timer = setTimeout(() => abort.abort(), wait);
    let response: Response;
    let value: unknown;
    try {
      response = await fetcher(url, {
        ...(body === null
          ? {}
          : {
              method: 'POST',
              headers: { 'content-type': 'application/json' },
              body: JSON.stringify(body),
            }),
        signal: abort.signal,
      });
      const text = await response.text();
      value = text ? JSON.parse(text) : {};
    } catch {
      // No answer, or one that is not from the engine (a proxy with nothing behind it).
      throw unreachable;
    } finally {
      clearTimeout(timer);
    }
    if (response.status === 401) lose();
    if (!response.ok) throw value;
    return value;
  }

  function lose() {
    authorised = false;
    if (stored(PAIRED_KEY)) removed = true;
    store(PAIRED_KEY, null);
    stopStream?.();
  }

  /** Learn who is answering: the Mac's link, or the dev server. Asked again until it is known. */
  function hello(): Promise<void> {
    found ??= (async () => {
      let response: Response;
      try {
        response = await fetcher('/hello', {});
      } catch {
        found = null;
        throw unreachable;
      }
      const answer = response.ok ? await response.json().catch(() => null) : null;
      // Only an answer, or no such page, says this is not the Mac's link. A proxy with nothing
      // behind it says neither.
      if (!response.ok && response.status !== 404) {
        found = null;
        throw unreachable;
      }
      if (answer?.product === 'talaria') engineName = answer.name;
      else if (__SANDBOX__)
        dev = httpTransport(fetcher as (i: string, n: RequestInit) => Promise<Response>);
      else {
        found = null;
        throw unreachable;
      }
    })();
    return found;
  }

  async function pair(body: { secret: string } | { code: string }) {
    // An iPad's browser calls itself a Mac's: the touch screen tells them apart.
    await request('/pair', { ...body, touch: navigator.maxTouchPoints > 1 }, READ_WAIT);
    authorised = true;
    removed = false;
    listen();
  }

  let ready: Promise<void> | null = null;

  /**
   * Who is answering, and then the pairing the address asked for. Nothing else is asked before
   * both are settled: a call without the cookie would answer 401 and undo the pairing.
   */
  async function settled(): Promise<void> {
    await hello();
    ready ??= (async () => {
      if (dev || !secret) return;
      const once = secret;
      secret = null;
      await pair({ secret: once }).catch((error) => {
        authorised = false;
        failure = (error as { message: string }).message;
      });
    })();
    await ready;
    // Listening that could not start while nothing answered starts now.
    listen();
  }

  const info = (): DeviceInfo => ({
    platform: 'web',
    name: 'This browser',
    role: authorised ? 'companion' : 'none',
    engineName,
    removed,
    canPair: true,
  });

  async function change(method: string, params: unknown): Promise<unknown> {
    const body = { request: requestNumber(), method, params };
    const until = Date.now() + CHANGE_WAIT;
    let told = false;
    for (;;) {
      try {
        return await request('/call', body, CHANGE_WAIT);
      } catch (error) {
        if (error !== unreachable) throw error;
        if (!told) for (const listener of checking) listener();
        told = true;
        if (Date.now() + RESEND_EVERY >= until) throw unconfirmed;
        await new Promise((resolve) => setTimeout(resolve, RESEND_EVERY));
      }
    }
  }

  async function read(method: string, params: unknown): Promise<unknown> {
    const body = { method, params };
    try {
      return await request('/call', body, READ_WAIT);
    } catch (error) {
      if (error !== unreachable) throw error;
      return request('/call', body, READ_WAIT);
    }
  }

  /** The theme belongs to this browser: the Mac is never told of it, and its own is ignored. */
  const withOwnTheme = (value: unknown) => {
    settings = value as Record<string, unknown>;
    return { ...settings, theme: stored(THEME_KEY) ?? 'system' };
  };

  async function send(method: string, params: unknown): Promise<unknown> {
    await settled();
    if (dev) return dev.send(method, params);
    if (method === 'settings_get') {
      return withOwnTheme(authorised ? await read(method, params) : settings);
    }
    if (method === 'settings_set') {
      const { theme, ...patch } = (params as { patch: Record<string, unknown> }).patch;
      if (typeof theme === 'string') store(THEME_KEY, theme);
      if (!Object.keys(patch).length) return withOwnTheme(settings);
      return withOwnTheme(await change(method, { patch }));
    }
    const value = await (READS.includes(method) ? read : change)(method, params);
    store(PAIRED_KEY, 'yes');
    return value;
  }

  /** Read the stream of changes for as long as someone is listening, reconnecting as needed. */
  function listen() {
    if (!changed || stopStream || dev || !authorised) return;
    let stopped = false;
    let abort = new AbortController();
    let backoff = 1000;
    let interrupted = false;
    let wake = () => {};
    stopStream = () => {
      stopped = true;
      stopStream = null;
      abort.abort();
      wake();
    };
    const run = async () => {
      while (!stopped) {
        abort = new AbortController();
        let quiet: ReturnType<typeof setTimeout> | undefined;
        const heard = () => {
          clearTimeout(quiet);
          quiet = setTimeout(() => {
            interrupted = true;
            for (const listener of silent) listener();
            abort.abort();
          }, SILENCE);
        };
        try {
          heard();
          const response = await fetcher('/changes', { signal: abort.signal });
          if (response.status === 401) {
            lose();
            changed?.();
            break;
          }
          if (!response.ok || !response.body) throw unreachable;
          backoff = 1000;
          if (interrupted) changed?.();
          interrupted = false;
          const reader = response.body.getReader();
          const decoder = new TextDecoder();
          let rest = '';
          for (;;) {
            const { value, done } = await reader.read();
            if (done) break;
            heard();
            const lines = (rest + decoder.decode(value, { stream: true })).split('\n');
            rest = lines.pop() ?? '';
            for (const line of lines) {
              if (line === 'event: changed') changed?.();
              else if (line === 'event: removed') {
                lose();
                removed = true;
                changed?.();
              }
            }
          }
        } catch {
          // Tried again below.
        }
        clearTimeout(quiet);
        if (stopped) break;
        interrupted = true;
        await new Promise<void>((resolve) => {
          wake = resolve;
          setTimeout(resolve, backoff);
        });
        backoff = Math.min(backoff * 2, LONGEST_BACKOFF);
      }
    };
    void run();
  }

  return {
    async device() {
      // A Mac that does not answer changes nothing about what this browser is.
      await settled().catch((error) => {
        if (error !== unreachable) throw error;
      });
      return dev ? dev.device() : info();
    },
    send,
    pair: {
      async scan() {
        throw { code: 'validation', message: 'A browser cannot scan. Type the code.' };
      },
      async code(_address, code) {
        await pair({ code });
        return info();
      },
      async leave() {
        store(PAIRED_KEY, null);
        authorised = false;
        stopStream?.();
        return info();
      },
    },
    onChecking(listener) {
      checking.add(listener);
      return () => checking.delete(listener);
    },
    onSilence(listener) {
      silent.add(listener);
      return () => silent.delete(listener);
    },
    pairError() {
      const message = failure;
      failure = null;
      return message;
    },
    subscribe(onChange) {
      changed = onChange;
      // The dev server has no stream: it is asked again when the window is focused.
      window.addEventListener('focus', onChange);
      void settled().then(listen, () => {});
      return () => {
        window.removeEventListener('focus', onChange);
        changed = null;
        stopStream?.();
      };
    },
  };
}
