/** A change that names its modules reads those and keeps the rest. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { fakeEngine } from '../test/fake-engine';
import { places, renderApp, waitingList } from '../test/render';

type Engine = ReturnType<typeof fakeEngine>;

/** What was asked since `from`: methods, and the modules queried. */
function asked(engine: Engine, from: number) {
  const calls = engine.calls.slice(from);
  return {
    methods: new Set(calls.map((c) => c.method)),
    modules: new Set(
      calls
        .filter((c) => c.method === 'module_query')
        .map((c) => (c.params as { module: string }).module),
    ),
  };
}
const quiet = () => new Promise((r) => setTimeout(r, 20));

describe('a change that names its modules', () => {
  it('reads the engine, the modules, Home and those modules only', async () => {
    const { engine } = await renderApp();
    await quiet();
    const from = engine.calls.length;
    engine.changed(['mail']);
    await quiet();
    const got = asked(engine, from);
    expect(got.methods).toEqual(new Set(['engine_info', 'modules_list', 'home', 'module_query']));
    expect(got.modules).toEqual(new Set(['mail']));
  });

  it('reads everything when it names none', async () => {
    const { engine } = await renderApp();
    await quiet();
    const from = engine.calls.length;
    engine.changed();
    await quiet();
    const got = asked(engine, from);
    expect(got.methods.has('settings_get')).toBe(true);
    expect(got.modules).toEqual(new Set(['mail', 'money']));
  });

  it('keeps what it did not read', async () => {
    const { engine, user } = await renderApp();
    await quiet();
    engine.changed(['mail']);
    await quiet();
    // The engine gone, what is shown of Transactions can only be what was kept.
    engine.drop();
    await user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    await screen.findByRole('radio', { name: 'Transactions' });
    expect(screen.queryByRole('heading', { name: 'Nothing saved for Transactions' })).toBeNull();
  });

  it('still reads what an overtaken reading owed', async () => {
    const { engine } = await renderApp();
    await quiet();
    const release = engine.hold('home');
    engine.changed(['mail']);
    await quiet();
    const from = engine.calls.length;
    engine.changed(['money']);
    await quiet();
    expect(asked(engine, from).modules).toEqual(new Set(['mail', 'money']));
    release();
    // And once that is in place, nothing more is owed.
    await quiet();
    const after = engine.calls.length;
    engine.changed(['money']);
    await quiet();
    expect(asked(engine, after).modules).toEqual(new Set(['money']));
  });

  it('reads everything after a reading that failed', async () => {
    const { engine } = await renderApp();
    await quiet();
    engine.refuse('home', 'Not now.');
    engine.changed(['mail']);
    await quiet();
    const from = engine.calls.length;
    engine.changed(['mail']);
    await quiet();
    expect(asked(engine, from).modules).toEqual(new Set(['mail', 'money']));
  });

  it('shows what a named module now holds', async () => {
    const { engine } = await renderApp();
    await quiet();
    engine.mail.act('archive', { id: 'm1' });
    expect(waitingList().getByRole('button', { name: /^Reply to Ada Vale/ })).toBeTruthy();
    engine.changed(['mail']);
    await waitFor(() =>
      expect(waitingList().queryByRole('button', { name: /^Reply to Ada Vale/ })).toBeNull(),
    );
  });

  it('does not lose a module’s view being read while another module changes', async () => {
    const { engine, user } = await renderApp();
    await user.click(within(places()).getByRole('button', { name: /^Transactions/ }));
    await quiet();
    const release = engine.hold('module_query');
    await user.click(within(document.body).getByRole('radio', { name: 'Transactions' }));
    engine.changed(['mail']);
    await quiet();
    release();
    await waitFor(() =>
      expect(
        within(document.body).getAllByRole('button', { name: /^Maple Residency/ }),
      ).not.toEqual([]),
    );
  });
});
