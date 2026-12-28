/** A view change reads only its module, and never puts an older answer over a newer one. */
import { describe, expect, it, vi } from 'vitest';
import { createClient } from '../lib/client/client';
import { registry } from '../modules';
import type { ApplyData } from '../modules/apply/adapter';
import type { MoneyData } from '../modules/money/adapter';
import { type FakeOptions, fakeEngine, PHONE } from '../test/fake-engine';
import { App } from './store.svelte';

async function start(options: FakeOptions = {}) {
  const engine = fakeEngine({ modules: ['money'], ...options });
  const app = new App(createClient(engine.transport), registry);
  await app.refresh();
  const money = () => app.data.money as MoneyData;
  /** The month the list in place was asked for. */
  const month = () => JSON.parse(money()?.asked || '{}').month as string | undefined;
  const see = async (tmonth: string) => {
    app.setView('money', { place: 'transactions', tmonth });
    await vi.waitFor(() => expect(month()).toBe(tmonth));
  };
  const asked = (from: number) =>
    engine.calls.slice(from).map((c) => {
      const p = c.params as { module?: string; name?: string } | null;
      return c.method === 'module_query' ? `${p!.module}.${p!.name}` : c.method;
    });
  return { engine, app, money, month, see, asked };
}

describe('a view change while the Mac answers', () => {
  it('asks only that module’s queries', async () => {
    const { engine, see, asked } = await start({ modules: ['mail', 'money'] });
    const from = engine.calls.length;
    await see('2026-11');
    expect(asked(from).sort()).toEqual(['money.overview', 'money.transactions']);
  });
});

/** Lets everything that can happen happen. */
const rest = () => new Promise((r) => setTimeout(r, 10));
const PHONE_MONEY: FakeOptions = { device: PHONE };

describe('answers that come late', () => {
  it('a whole reading begun before a view changed never puts the old view back', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    const release = engine.hold('module_query');
    const old = app.refresh();
    await rest();
    await see('2026-10');
    release();
    await old;
    expect(month()).toBe('2026-10');
  });

  it('a whole reading waits for a view asked for after it', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    const first = engine.hold('module_query');
    let done = false;
    const old = app
      .refresh(() => {})
      .then(() => {
        done = true;
      });
    await rest();
    const second = engine.hold('module_query');
    app.setView('money', { tmonth: '2026-10' });
    await rest();
    first();
    await rest();
    expect(done).toBe(false);
    expect(month()).toBe('2026-11');
    second();
    await old;
    expect(month()).toBe('2026-10');
  });

  it('a view read begun before a whole reading is dropped once that is shown', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    const release = engine.hold('module_query');
    const slow = app.showMore('money');
    await rest();
    await app.refresh();
    const shown = app.data.money;
    release();
    await slow;
    expect(app.data.money).toBe(shown);
    expect(month()).toBe('2026-11');
  });

  it('an earlier view change never replaces a later one, and resolves after it', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    const first = engine.hold('module_query');
    let done = false;
    const slow = app.showMore('money').then(() => {
      done = true;
    });
    await rest();
    const second = engine.hold('module_query');
    app.setView('money', { tmonth: '2026-10' });
    await rest();
    first();
    await rest();
    expect(done).toBe(false);
    second();
    await slow;
    expect(month()).toBe('2026-10');
  });
});

describe('a view read the Mac does not answer', () => {
  it('turns the app offline and shows the saved copy of that view', async () => {
    const { engine, app, month, see } = await start(PHONE_MONEY);
    await see('2026-10');
    await see('2026-11');
    engine.drop();
    await app.showMore('money');
    app.setView('money', { tmonth: '2026-10' });
    await vi.waitFor(() => expect(app.offline).toBe(true));
    await vi.waitFor(() => expect(month()).toBe('2026-10'));
  });

  it('stays offline when a reading asked for before it lands', async () => {
    const { engine, app, see } = await start();
    await see('2026-11');
    const release = engine.hold('module_query');
    const old = app.refresh();
    await rest();
    engine.drop();
    app.setView('money', { tmonth: '2026-10' });
    await vi.waitFor(() => expect(app.offline).toBe(true));
    release();
    await old;
    expect(app.offline).toBe(true);
  });

  it('is asked again when an earlier reading then finds the Mac answering', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    const release = engine.hold('module_query');
    const old = app.refresh();
    await rest();
    // Heard to be silent, as by the change stream.
    app.offline = true;
    app.setView('money', { tmonth: '2026-10' });
    await rest();
    release();
    await old;
    expect(app.offline).toBe(false);
    expect(month()).toBe('2026-10');
  });
});

describe('what else a whole reading guarantees', () => {
  it('a device that is no longer paired is handled the same way', async () => {
    const { engine, app } = await start(PHONE_MONEY);
    engine.remove();
    engine.refuse('module_query', 'Pair this device again.', 'not_paired');
    await app.showMore('money');
    expect(app.device.role).toBe('none');
    expect(app.data).toEqual({});
  });

  it('a module whose contract differs still reads only the saved copy', async () => {
    const { engine, app, month, see, asked } = await start(PHONE_MONEY);
    await see('2026-10');
    await see('2026-11');
    engine.modules[0]!.contract = 'other';
    await app.refresh();
    const from = engine.calls.length;
    await see('2026-10');
    expect(month()).toBe('2026-10');
    expect(asked(from)).toEqual([]);
  });

  it('marks a module that fails as broken, and clears that once it works', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    engine.refuse('module_query', 'The database is locked.');
    await app.showMore('money');
    expect(app.broken.money).toBe('The database is locked.');
    expect(app.data.money).toBeUndefined();
    await app.showMore('money');
    expect(app.broken).toEqual({});
    expect(month()).toBe('2026-11');
  });
});

describe('on a phone, a question asked before', () => {
  async function visited() {
    const at = await start(PHONE_MONEY);
    await at.see('2026-10');
    await at.see('2026-11');
    return at;
  }

  it('shows the saved copy at once, then the live answer', async () => {
    const { engine, app, month } = await visited();
    const release = engine.hold('module_query');
    app.setView('money', { tmonth: '2026-10' });
    await vi.waitFor(() => expect(month()).toBe('2026-10'));
    expect(app.offline).toBe(false);
    const copy = app.data.money;
    release();
    await vi.waitFor(() => expect(app.data.money).not.toBe(copy));
    expect(month()).toBe('2026-10');
  });

  it('keeps the saved copy out once the live answer is in', async () => {
    const { app } = await visited();
    app.setView('money', { tmonth: '2026-10' });
    await vi.waitFor(() => expect(app.data.money).toBeDefined());
    await app.showMore('money');
    const live = app.data.money;
    await rest();
    expect(app.data.money).toBe(live);
  });

  it('is not shown on the Mac itself, which keeps no copy', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-10');
    await see('2026-11');
    const release = engine.hold('module_query');
    app.setView('money', { tmonth: '2026-10' });
    await rest();
    expect(month()).toBe('2026-11');
    release();
    await vi.waitFor(() => expect(month()).toBe('2026-10'));
  });
});

describe('a saved copy from before the last change', () => {
  const PETS = { new: true, id: 'c-pets', name: 'Pets', colour: 1, icon: 'tag', counts: true };

  /** Asks for October again with the live answer held, and says what shows meanwhile. */
  async function meanwhile({ engine, app, month }: Awaited<ReturnType<typeof start>>) {
    const release = engine.hold('module_query');
    app.setView('money', { tmonth: '2026-10' });
    await rest();
    const shown = month();
    release();
    await vi.waitFor(() => expect(month()).toBe('2026-10'));
    return shown;
  }
  async function visited() {
    const at = await start(PHONE_MONEY);
    await at.see('2026-10');
    await at.see('2026-11');
    await rest();
    return at;
  }

  it('is not shown after a change made here', async () => {
    const at = await visited();
    await at.app.quietly('money', 'category_save', PETS);
    expect(await meanwhile(at)).toBe('2026-11');
  });

  it('is not shown after an Undo here', async () => {
    const at = await visited();
    await at.app.undoToken({ module: 'money', token: 'u1' });
    await at.see('2026-11');
    // The whole reading after the Undo asked for November only.
    expect(await meanwhile(at)).toBe('2026-11');
  });

  // With a Mac that numbers nothing: the phone says this for a change there, and also each time
  // it has been away and listens again, so it cannot tell that anything did change.
  it('still shows past payments after the phone says something may have changed', async () => {
    const at = await visited();
    const stop = at.app.start();
    await rest();
    at.engine.changed();
    await rest();
    expect(await meanwhile(at)).toBe('2026-10');
    stop();
  });

  it('is still known to be old after the app starts again', async () => {
    const at = await visited();
    await at.app.quietly('money', 'category_save', PETS);
    const app = new App(createClient(at.engine.transport), registry);
    await app.refresh();
    const month = () => JSON.parse((app.data.money as MoneyData).asked || '{}').month;
    app.setView('money', { place: 'transactions', tmonth: '2026-11' });
    await vi.waitFor(() => expect(month()).toBe('2026-11'));
    expect(await meanwhile({ ...at, app, month })).toBe('2026-11');
  });

  it('is shown when it was read after the change', async () => {
    const at = await visited();
    await at.app.quietly('money', 'category_save', PETS);
    await rest();
    await at.see('2026-10');
    await at.see('2026-11');
    expect(await meanwhile(at)).toBe('2026-10');
  });

  it('is still shown while the Mac is away', async () => {
    const at = await visited();
    await at.app.quietly('money', 'category_save', PETS);
    at.engine.drop();
    at.app.setView('money', { tmonth: '2026-10' });
    await vi.waitFor(() => expect(at.month()).toBe('2026-10'));
    expect(at.app.offline).toBe(true);
  });

  it('keeps the time it was read, for what counts on from then', async () => {
    const { engine, app } = await start({ modules: ['apply'], device: PHONE });
    const jobs = () => app.data.apply as ApplyData;
    const search = async (text: string) => {
      app.setView('apply', { search: text });
      await vi.waitFor(() => expect(jobs().input.search ?? '').toBe(text));
    };
    vi.useFakeTimers({ toFake: ['Date'] });
    const first = Date.now() + 1000;
    vi.setSystemTime(first);
    await search('a');
    await search('');
    vi.setSystemTime(first + 60_000);
    const release = engine.hold('module_query');
    app.setView('apply', { search: 'a' });
    await vi.waitFor(() => expect(jobs().input.search).toBe('a'));
    expect(jobs().readAt).toBe(first);
    release();
    await vi.waitFor(() => expect(jobs().readAt).toBeGreaterThanOrEqual(first + 60_000));
    vi.useRealTimers();
  });
});

describe('a saved copy of what goes on by itself, such as a job being applied to', () => {
  async function jobs(before?: ReturnType<typeof fakeEngine>) {
    const engine = before ?? fakeEngine({ modules: ['apply'], device: PHONE });
    const app = new App(createClient(engine.transport), registry);
    await app.refresh();
    const asked = () => (app.data.apply as ApplyData).input.search ?? '';
    const search = async (text: string) => {
      app.setView('apply', { search: text });
      await vi.waitFor(() => expect(asked()).toBe(text));
    };
    /** Searches for `a` again with the live answer held, and says what shows meanwhile. */
    const meanwhile = async () => {
      const release = engine.hold('module_query');
      app.setView('apply', { search: 'a' });
      await rest();
      const shown = asked();
      release();
      await vi.waitFor(() => expect(asked()).toBe('a'));
      return shown;
    };
    return { engine, app, search, meanwhile };
  }
  async function visited() {
    const at = await jobs();
    await rest();
    await at.search('a');
    await at.search('');
    await rest();
    return at;
  }

  it('is shown while nothing can have changed', async () => {
    const { meanwhile } = await visited();
    expect(await meanwhile()).toBe('a');
  });

  it('is not shown after the phone says something may have changed', async () => {
    const { engine, app, meanwhile } = await visited();
    const stop = app.start();
    await rest();
    engine.changed();
    await rest();
    expect(await meanwhile()).toBe('');
    stop();
  });

  it('is not shown when it was read before the app was opened', async () => {
    const { engine } = await visited();
    const again = await jobs(engine);
    expect(await again.meanwhile()).toBe('');
  });
});

/** From here the Mac numbers what it holds, and the phone says whether a copy is that. */
function judged(engine: ReturnType<typeof fakeEngine>, current: boolean) {
  const saved = engine.transport.saved!;
  engine.transport.saved = async (method, params) => {
    const copy = await saved(method, params);
    return copy && { ...copy, current };
  };
}

describe('a saved copy the phone can judge', () => {
  async function money(current: boolean) {
    const at = await start(PHONE_MONEY);
    await at.see('2026-10');
    await at.see('2026-11');
    await rest();
    judged(at.engine, current);
    /** Asks for October again with the live answer held, and says what shows meanwhile. */
    const meanwhile = async () => {
      const release = at.engine.hold('module_query');
      at.app.setView('money', { tmonth: '2026-10' });
      await rest();
      const shown = at.month();
      release();
      await vi.waitFor(() => expect(at.month()).toBe('2026-10'));
      return shown;
    };
    return { ...at, meanwhile };
  }

  it('known to be old is not shown, not even of past payments', async () => {
    const { meanwhile } = await money(false);
    expect(await meanwhile()).toBe('2026-11');
  });

  it('known to be current is shown, whatever goes on by itself', async () => {
    const engine = fakeEngine({ modules: ['apply'], device: PHONE });
    const app = new App(createClient(engine.transport), registry);
    await app.refresh();
    const asked = () => (app.data.apply as ApplyData).input.search ?? '';
    const search = async (text: string) => {
      app.setView('apply', { search: text });
      await vi.waitFor(() => expect(asked()).toBe(text));
    };
    await rest();
    await search('a');
    await search('');
    await rest();
    judged(engine, true);
    // Read before this opening, and the phone has since said that it listens again.
    const again = new App(createClient(engine.transport), registry);
    await again.refresh();
    const stop = again.start();
    await rest();
    engine.changed();
    await rest();
    const release = engine.hold('module_query');
    again.setView('apply', { search: 'a' });
    await vi.waitFor(() => expect((again.data.apply as ApplyData).input.search).toBe('a'));
    release();
    stop();
  });

  it('known to be current is still not shown after a change made here', async () => {
    const { app, meanwhile } = await money(true);
    await app.quietly('money', 'category_save', {
      new: true,
      id: 'c-pets',
      name: 'Pets',
      colour: 1,
      icon: 'tag',
      counts: true,
    });
    expect(await meanwhile()).toBe('2026-11');
  });

  it('known to be old is still shown while the Mac is away', async () => {
    const { engine, app, month } = await money(false);
    engine.drop();
    app.setView('money', { tmonth: '2026-10' });
    await vi.waitFor(() => expect(month()).toBe('2026-10'));
    expect(app.offline).toBe(true);
  });
});

describe('a whole reading that fails after a later view read got through', () => {
  it('does not turn the app offline, and reads again', async () => {
    const { engine, app, see, asked } = await start();
    await see('2026-11');
    const release = engine.hold('engine_info');
    const old = app.refresh();
    await rest();
    await see('2026-10');
    engine.refuse('modules_list', 'Could not reach your Mac.', 'unreachable');
    const from = engine.calls.length;
    release();
    await old;
    expect(app.offline).toBe(false);
    expect(asked(from)).toContain('home');
  });

  it('waits for one still on its way before saying the Mac is away', async () => {
    const { engine, app, month, see } = await start();
    await see('2026-11');
    const release = engine.hold('engine_info');
    const old = app.refresh();
    await rest();
    const answer = engine.hold('module_query');
    app.setView('money', { tmonth: '2026-10' });
    await rest();
    engine.refuse('modules_list', 'Could not reach your Mac.', 'unreachable');
    release();
    await rest();
    expect(app.offline).toBe(false);
    answer();
    await old;
    expect(app.offline).toBe(false);
    expect(month()).toBe('2026-10');
  });
});
