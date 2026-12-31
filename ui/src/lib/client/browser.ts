/**
 * The interface served to a browser by the Mac itself: same-origin calls, a stream of changes and
 * pairing by cookie. Where there is no /hello this is the Sandbox's dev server instead.
 */
import { DEFAULT_SETTINGS } from './defaults';
import { type DeviceInfo, httpTransport, type OnChange, type Transport } from './transport';

type Fetcher = (input: string, init?: RequestInit) => Promise<Response>;

/**
 * Calls that change nothing. Every other one is numbered, so that a method nobody has listed here
 * is still never run twice.
 */
export const READS = [
  'engine_info',
  'modules_list',
  'settings_get',
  'module_settings_get',
  'home',
  'module_query',
  'activity_page',
  'devices_list',
  'ai_view',
  'ai_usage',
  'ai_requests',
  'ai_found',
  'ai_models',
];
const READ_WAIT = 10_000;
/** How long one go at a change is waited for before it is asked again. */
const ANSWER_WAIT = 20_000;
/** A change is given up only after this long without reaching the Mac. */
const RETRY_FOR = 30_000;
const RESEND_EVERY = 2000;
const SILENCE = 25_000;
const LONGEST_BACKOFF = 10_000;

const THEME_KEY = 'talaria.ownTheme';
const TEXT_SIZE_KEY = 'talaria.ownTextSize';
const PAIRED_KEY = 'talaria.paired';
const unreachable = { code: 'unreachable', message: 'Could not reach your Mac.' };
/** Waited for long enough to ask again, which alone does not say the Mac was not reached. */
const slow = { ...unreachable };
const missed = (error: unknown) => error === unreachable || error === slow;
/** The Mac's 202: the change under this number is still running. */
const PENDING = Symbol('still running');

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
    // Without storage the theme follows the system and the text is Standard.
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

/** The modules a `data:` line names; `null`, everything, where it names none. */
function named(line: string): string[] | null {
  try {
    const { modules } = JSON.parse(line.slice('data:'.length));
    return Array.isArray(modules) ? modules : null;
  } catch {
    return null;
  }
}

export function browserTransport(
  fetcher: Fetcher = (input, init) => fetch(input, init),
): Transport {
  let secret = takeSecret();
  let failure: string | null = null;
  let authorised = true;
  let removed = false;
  let engineName: string | null = null;
  let settings: Record<string, unknown> = DEFAULT_SETTINGS;
  let dev: Transport | null = null;
  let found: Promise<void> | null = null;
  let changed: OnChange | null = null;
  let stopStream: (() => void) | null = null;
  const checking = new Set<() => void>();
  const silent = new Set<() => void>();

  /**
   * The Mac's answer, or `PENDING`. Its refusals are thrown; anything that is not from it (an
   * empty 502 from a proxy, a page) is the same as no answer.
   */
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
      value = JSON.parse(await response.text());
    } catch {
      throw abort.signal.aborted ? slow : unreachable;
    } finally {
      clearTimeout(timer);
    }
    if (response.status === 202) return PENDING;
    if (response.ok) return value;
    const { code, message } = (value ?? {}) as { code?: unknown; message?: unknown };
    if (typeof code !== 'string' || typeof message !== 'string') throw unreachable;
    if (code === 'not_paired') lose();
    throw value;
  }

  /** An answer that must be there now: only a change can be still running. */
  async function answered(url: string, body: unknown): Promise<unknown> {
    const value = await request(url, body, READ_WAIT);
    if (value === PENDING) throw unreachable;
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
    await answered('/pair', { ...body, touch: navigator.maxTouchPoints > 1 });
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
      // A browser that is already signed in has no use for the link, used or not.
      const signedIn = await answered('/call', { method: 'engine_info', params: null }).then(
        () => true,
        () => false,
      );
      if (signedIn) {
        store(PAIRED_KEY, 'yes');
        return;
      }
      await pair({ secret: once }).catch((error) => {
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

  /** Asked under one number until the Mac says what became of it. */
  async function change(method: string, params: unknown): Promise<unknown> {
    const body = { request: requestNumber(), method, params };
    let until: number | null = null;
    let waited = false;
    let told = false;
    for (;;) {
      try {
        const value = await request('/call', body, ANSWER_WAIT);
        if (value !== PENDING) return value;
        until = null;
        waited = false;
      } catch (error) {
        if (!missed(error)) throw error;
        // Lost, or slow and then not reached either: not merely taking its time.
        if (!told && (error === unreachable || waited)) {
          told = true;
          for (const listener of checking) listener();
        }
        waited ||= error === slow;
        until ??= Date.now() + RETRY_FOR;
        if (Date.now() >= until) throw unconfirmed;
      }
      await new Promise((resolve) => setTimeout(resolve, RESEND_EVERY));
    }
  }

  async function read(method: string, params: unknown): Promise<unknown> {
    const body = { method, params };
    try {
      return await answered('/call', body);
    } catch (error) {
      if (!missed(error)) throw error;
      return answered('/call', body);
    }
  }

  /**
   * The theme and text size belong to this browser: the Mac is never told of them, and its own are
   * ignored.
   */
  const withOwnLook = (value: unknown) => {
    settings = value as Record<string, unknown>;
    return {
      ...settings,
      theme: stored(THEME_KEY) ?? 'system',
      textSize: stored(TEXT_SIZE_KEY) ?? 'standard',
    };
  };

  async function send(method: string, params: unknown): Promise<unknown> {
    await settled();
    if (dev) return dev.send(method, params);
    if (method === 'settings_get') {
      return withOwnLook(authorised ? await read(method, params) : settings);
    }
    if (method === 'settings_set') {
      const { theme, textSize, ...patch } = (params as { patch: Record<string, unknown> }).patch;
      if (typeof theme === 'string') store(THEME_KEY, theme);
      if (typeof textSize === 'string') store(TEXT_SIZE_KEY, textSize);
      if (!Object.keys(patch).length) return withOwnLook(settings);
      return withOwnLook(await change(method, { patch }));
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
            changed?.(null);
            break;
          }
          if (!response.ok || !response.body) throw unreachable;
          backoff = 1000;
          if (interrupted) changed?.(null);
          interrupted = false;
          const reader = response.body.getReader();
          const decoder = new TextDecoder();
          let rest = '';
          // The modules are named on the line after the event.
          let naming = false;
          for (;;) {
            const { value, done } = await reader.read();
            if (done) break;
            heard();
            const lines = (rest + decoder.decode(value, { stream: true })).split('\n');
            rest = lines.pop() ?? '';
            for (const line of lines) {
              if (naming) {
                naming = false;
                changed?.(named(line));
              }
              if (line === 'event: changed') naming = true;
              else if (line === 'event: removed') {
                lose();
                removed = true;
                changed?.(null);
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
        if (!missed(error)) throw error;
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
      const all = () => onChange(null);
      // The dev server has no stream: it is asked again when the window is focused.
      window.addEventListener('focus', all);
      void settled().then(listen, () => {});
      return () => {
        window.removeEventListener('focus', all);
        changed = null;
        stopStream?.();
      };
    },
  };
}
