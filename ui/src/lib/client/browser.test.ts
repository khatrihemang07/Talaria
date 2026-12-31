/** The browser client, over a fake server that speaks the link's HTTP surface. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import bindings from './bindings.ts?raw';
import { browserTransport, READS } from './browser';

type Call = { url: string; body: { request?: string; method?: string; params?: unknown } | null };

function server() {
  const calls: Call[] = [];
  const state = {
    paired: true,
    lose: 0,
    pairTakes: 0,
    /** What the next calls get instead of an answer; `hang` never answers. */
    next: [] as (Response | 'hang')[],
  };
  let stream: ReadableStreamDefaultController<Uint8Array> | null = null;
  const settings = { theme: 'light', scene: 'follow', sidebarWidth: 232 };
  const json = (value: unknown, status = 200) => new Response(JSON.stringify(value), { status });
  const fetcher = async (url: string, init?: RequestInit) => {
    const body = init?.body ? JSON.parse(init.body as string) : null;
    calls.push({ url, body });
    if (url === '/hello') return json({ product: 'talaria', name: 'Sam’s MacBook' });
    if (url === '/pair') {
      if (body.secret !== 'sesame' && body.code !== '48210937') {
        return json({ code: 'validation', message: 'That is not the code on your Mac.' }, 400);
      }
      // Over a network the cookie takes a moment to come back.
      await new Promise((resolve) => setTimeout(resolve, state.pairTakes));
      state.paired = true;
      return json({});
    }
    if (!state.paired) return json({ code: 'not_paired', message: 'Not paired.' }, 401);
    if (url === '/changes') {
      return new Response(
        new ReadableStream<Uint8Array>({
          start(controller) {
            stream = controller;
            init?.signal?.addEventListener('abort', () => controller.error(new Error('aborted')));
          },
        }),
      );
    }
    const instead = state.next.shift();
    if (instead === 'hang') {
      return new Promise<Response>((_, reject) => {
        init?.signal?.addEventListener('abort', () => reject(new Error('aborted')));
      });
    }
    if (instead) return instead;
    if (state.lose > 0) {
      state.lose -= 1;
      throw new TypeError('Failed to fetch');
    }
    return json(body.method === 'settings_get' ? settings : { message: 'Done.' });
  };
  return {
    calls,
    state,
    fetcher,
    say: (text: string) => stream!.enqueue(new TextEncoder().encode(text)),
  };
}

beforeEach(() => {
  localStorage.clear();
  window.history.replaceState(null, '', '/');
});
afterEach(() => vi.useRealTimers());

describe('the browser client', () => {
  it('pairs with the secret in the address once, and takes it out of the address bar', async () => {
    window.history.replaceState(null, '', '/pair#sesame');
    const mac = server();
    mac.state.paired = false;
    const transport = browserTransport(mac.fetcher);
    expect(window.location.hash).toBe('');
    expect(window.location.pathname).toBe('/');
    await expect(transport.device()).resolves.toMatchObject({
      platform: 'web',
      role: 'companion',
      engineName: 'Sam’s MacBook',
    });
    await transport.device();
    expect(mac.calls.filter((c) => c.url === '/pair').map((c) => c.body)).toEqual([
      { secret: 'sesame', touch: false },
    ]);
  });

  it('says when its screen is touched, so an iPad is not named a Mac', async () => {
    Object.defineProperty(navigator, 'maxTouchPoints', { value: 5, configurable: true });
    const mac = server();
    mac.state.paired = false;
    await browserTransport(mac.fetcher).pair!.code(null, '48210937');
    expect(mac.calls.find((c) => c.url === '/pair')!.body).toEqual({
      code: '48210937',
      touch: true,
    });
    Reflect.deleteProperty(navigator, 'maxTouchPoints');
  });

  it('stays paired when it listens while the secret is still being used', async () => {
    vi.useFakeTimers();
    window.history.replaceState(null, '', '/pair#sesame');
    const mac = server();
    mac.state.paired = false;
    mac.state.pairTakes = 200;
    const transport = browserTransport(mac.fetcher);
    const changed = vi.fn();
    // As the app does: it asks what it is and listens for changes at once.
    const asked = transport.device();
    const stop = transport.subscribe(changed);
    await vi.advanceTimersByTimeAsync(200);
    await expect(asked).resolves.toMatchObject({ role: 'companion', removed: false });
    await vi.advanceTimersByTimeAsync(0);
    await expect(transport.device()).resolves.toMatchObject({ role: 'companion' });
    const urls = mac.calls.map((c) => c.url);
    expect(urls.filter((u) => u === '/changes')).toHaveLength(1);
    expect(urls.indexOf('/changes')).toBeGreaterThan(urls.indexOf('/pair'));
    mac.say('event: changed\ndata: {}\n\n');
    await vi.advanceTimersByTimeAsync(0);
    expect(changed).toHaveBeenCalledTimes(1);
    stop();
  });

  it('is not connected once the Mac says 401, and connects again with a code', async () => {
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    await transport.send('home', null);
    mac.state.paired = false;
    await expect(transport.send('home', null)).rejects.toMatchObject({ code: 'not_paired' });
    await expect(transport.device()).resolves.toMatchObject({ role: 'none', removed: true });
    await expect(transport.pair!.code(null, '00000000')).rejects.toMatchObject({
      message: 'That is not the code on your Mac.',
    });
    await expect(transport.pair!.code(null, '48210937')).resolves.toMatchObject({
      role: 'companion',
      removed: false,
    });
  });

  it('keeps the theme to itself', async () => {
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    await transport.device();
    await expect(
      transport.send('settings_set', { patch: { theme: 'dark' } }),
    ).resolves.toMatchObject({ theme: 'dark' });
    expect(mac.calls.some((c) => c.body?.method === 'settings_set')).toBe(false);
    await expect(transport.send('settings_get', null)).resolves.toMatchObject({ theme: 'dark' });
  });

  it('keeps the text size to itself, standard until chosen', async () => {
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    await transport.device();
    await expect(transport.send('settings_get', null)).resolves.toMatchObject({
      textSize: 'standard',
    });
    mac.state.lose = 1000;
    await expect(
      transport.send('settings_set', { patch: { theme: 'dark', textSize: 'large' } }),
    ).resolves.toMatchObject({ theme: 'dark', textSize: 'large' });
    expect(mac.calls.some((c) => c.body?.method === 'settings_set')).toBe(false);
  });

  it('asks for a lost change again under the same number, then gives up', async () => {
    vi.useFakeTimers();
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    await transport.device();
    const checking = vi.fn();
    transport.onChecking!(checking);

    mac.state.lose = 1;
    const found = transport.send('module_act', { module: 'mail' });
    await vi.advanceTimersByTimeAsync(3000);
    await expect(found).resolves.toEqual({ message: 'Done.' });
    const numbers = mac.calls
      .filter((c) => c.body?.method === 'module_act')
      .map((c) => c.body!.request);
    expect(numbers).toHaveLength(2);
    expect(numbers[0]).toMatch(/^[0-9a-f]{32}$/);
    expect(numbers[1]).toBe(numbers[0]);
    expect(checking).toHaveBeenCalledTimes(1);

    mac.state.lose = 1000;
    const never = expect(transport.send('undo', {})).rejects.toMatchObject({
      code: 'unconfirmed',
      message: 'Your Mac did not confirm this. Check before trying again.',
    });
    await vi.advanceTimersByTimeAsync(40_000);
    await never;
  });

  it('numbers a method it has never heard of, and never repeats it under another', async () => {
    vi.useFakeTimers();
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    await transport.device();
    mac.state.lose = 1;
    const sent = transport.send('something_new', {});
    await vi.advanceTimersByTimeAsync(3000);
    await sent;
    const numbers = mac.calls
      .filter((c) => c.body?.method === 'something_new')
      .map((c) => c.body!.request);
    expect(numbers).toHaveLength(2);
    expect(numbers[0]).toMatch(/^[0-9a-f]{32}$/);
    expect(numbers[1]).toBe(numbers[0]);

    await transport.send('activity_page', {});
    expect(mac.calls.at(-1)!.body!.request).toBeUndefined();
  });

  /** A change in flight: what it came to, and the numbers it was asked under. */
  async function changing() {
    vi.useFakeTimers();
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    await transport.device();
    const checking = vi.fn();
    transport.onChecking!(checking);
    const outcome: { value?: unknown; error?: unknown } = {};
    const send = () =>
      void transport.send('module_act', {}).then(
        (value) => {
          outcome.value = value;
        },
        (error) => {
          outcome.error = error;
        },
      );
    const numbers = () =>
      mac.calls.filter((c) => c.body?.method === 'module_act').map((c) => c.body!.request);
    return { mac, transport, checking, outcome, send, numbers };
  }
  const running = () => new Response('{}', { status: 202 });

  it('keeps asking under the same number for as long as the Mac says it is still running', async () => {
    const { mac, checking, outcome, send, numbers } = await changing();
    mac.state.next = Array.from({ length: 40 }, running);
    send();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(outcome).toEqual({});
    await vi.advanceTimersByTimeAsync(30_000);
    expect(outcome).toEqual({ value: { message: 'Done.' } });
    expect(numbers()).toHaveLength(41);
    expect(new Set(numbers()).size).toBe(1);
    expect(checking).not.toHaveBeenCalled();
  });

  it.each([
    ['an empty 502', () => new Response('', { status: 502 })],
    ['a page', () => new Response('<!doctype html>', { status: 200 })],
    ['an empty object with an error status', () => new Response('{}', { status: 500 })],
    ['an empty answer', () => new Response('', { status: 200 })],
    ['a 401 that is not the Mac’s', () => new Response('', { status: 401 })],
  ])('takes %s for not having reached the Mac', async (_, answer) => {
    const { mac, transport, outcome, send, numbers } = await changing();
    mac.state.next = [answer()];
    send();
    await vi.advanceTimersByTimeAsync(5000);
    expect(outcome).toEqual({ value: { message: 'Done.' } });
    expect(numbers()).toHaveLength(2);
    expect(numbers()[1]).toBe(numbers()[0]);
    await expect(transport.device()).resolves.toMatchObject({ role: 'companion' });

    mac.state.next = Array.from({ length: 100 }, answer);
    delete outcome.value;
    send();
    await vi.advanceTimersByTimeAsync(40_000);
    expect(outcome).toMatchObject({ error: { code: 'unconfirmed' } });
  });

  it('never calls a slow change unconfirmed, nor says the connection dropped', async () => {
    const { mac, checking, outcome, send, numbers } = await changing();
    mac.state.next = ['hang', ...Array.from({ length: 30 }, running)];
    send();
    await vi.advanceTimersByTimeAsync(120_000);
    expect(outcome).toEqual({ value: { message: 'Done.' } });
    expect(new Set(numbers()).size).toBe(1);
    expect(checking).not.toHaveBeenCalled();
  });

  it.each([true, false])(
    'opening a used pairing link, signed in: %s, does not touch a session',
    async (signedIn) => {
      window.history.replaceState(null, '', '/pair#used');
      const mac = server();
      mac.state.paired = signedIn;
      const transport = browserTransport(mac.fetcher);
      expect(window.location.pathname).toBe('/');
      await expect(transport.device()).resolves.toMatchObject({
        role: signedIn ? 'companion' : 'none',
      });
      expect(mac.calls.filter((c) => c.url === '/pair')).toHaveLength(signedIn ? 0 : 1);
      expect(transport.pairError!()).toBe(signedIn ? null : 'That is not the code on your Mac.');
    },
  );

  it('places every method of the API among the reads or the changes', () => {
    const api = bindings.slice(bindings.indexOf('export type Api = {'));
    const methods = [...api.slice(0, api.indexOf('\n};')).matchAll(/^\t(\w+): \{/gm)].map(
      (m) => m[1],
    );
    const changes = [
      'module_set_enabled',
      'settings_set',
      'module_setting_set',
      'module_data_remove',
      'module_act',
      'undo',
      'device_pair_start',
      'device_pair_cancel',
      'device_remove',
      'browser_access_set',
      'ai_connection_save',
      'ai_connection_remove',
      'ai_connection_test',
      'ai_default_set',
      'ai_module_set',
    ];
    expect([...READS, ...changes].sort()).toEqual(methods.sort());
  });

  it('passes on changes, and says when the stream has been silent for 25 s', async () => {
    vi.useFakeTimers();
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    const changed = vi.fn();
    const silent = vi.fn();
    transport.onSilence!(silent);
    await transport.device();
    const stop = transport.subscribe(changed);
    await vi.advanceTimersByTimeAsync(0);
    mac.say('event: changed\ndata: \n\n');
    await vi.advanceTimersByTimeAsync(0);
    expect(changed).toHaveBeenCalledTimes(1);
    mac.say(': still here\n\n');
    await vi.advanceTimersByTimeAsync(24_000);
    expect(silent).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(2000);
    expect(silent).toHaveBeenCalledTimes(1);
    stop();
  });

  it('passes on which modules changed, also where the line arrives in two pieces', async () => {
    vi.useFakeTimers();
    const mac = server();
    const transport = browserTransport(mac.fetcher);
    const changed = vi.fn();
    await transport.device();
    const stop = transport.subscribe(changed);
    await vi.advanceTimersByTimeAsync(0);
    const says = async (text: string) => {
      mac.say(text);
      await vi.advanceTimersByTimeAsync(0);
    };
    await says('event: changed\ndata: {"state":"1","mod');
    expect(changed).not.toHaveBeenCalled();
    await says('ules":["mail"]}\n\n');
    expect(changed).toHaveBeenLastCalledWith(['mail']);
    await says('event: changed\ndata: {"state":"2"}\n\n');
    expect(changed).toHaveBeenLastCalledWith(null);
    await says('event: changed\ndata: {"state":"3","modules":null}\n\n');
    expect(changed).toHaveBeenLastCalledWith(null);
    expect(changed).toHaveBeenCalledTimes(3);
    stop();
  });

  it('is still a companion when the Mac answers nothing at first, and listens once it does', async () => {
    const mac = server();
    let up = false;
    // Tailscale with nothing behind it answers 502.
    const transport = browserTransport(async (url, init) =>
      up ? mac.fetcher(url, init) : new Response('', { status: 502 }),
    );
    const stop = transport.subscribe(() => {});
    await expect(transport.device()).resolves.toMatchObject({ platform: 'web', role: 'companion' });
    await expect(transport.send('engine_info', null)).rejects.toMatchObject({
      code: 'unreachable',
    });
    up = true;
    await transport.send('home', null);
    expect(mac.calls.some((c) => c.url === '/changes')).toBe(true);
    stop();
  });

  it('works as the dev server’s client where there is no /hello', async () => {
    const calls: string[] = [];
    const transport = browserTransport(async (url) => {
      calls.push(url);
      return url === '/hello'
        ? new Response('<!doctype html>')
        : new Response('{"version":"0.1.0"}');
    });
    await expect(transport.device()).resolves.toMatchObject({ role: 'engine', platform: 'macos' });
    await expect(transport.send('engine_info', null)).resolves.toEqual({ version: '0.1.0' });
    expect(calls).toEqual(['/hello', '/call']);
  });
});
