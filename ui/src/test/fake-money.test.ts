/**
 * The fake must speak as the engine does, or the screens' tests prove little. Without running
 * Rust, this reads the engine's source: every title and sentence the fake says is written there,
 * and its ids begin as the engine's do.
 */
/// <reference types="node" />
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fakeMoney, SAID } from './fake-money';

const files = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
const engine = files('../crates/modules/money/src')
  .map((path) => readFileSync(path, 'utf8'))
  .join('\n')
  // A string that runs on to the next line is one string.
  .replace(/\\\n\s*/g, '');

describe('the fake engine’s Transactions', () => {
  it.each(Object.entries(SAID))('says %s as the engine does', (_, words) => {
    expect(engine).toContain(`"${words}"`);
  });

  it('begins its ids as the engine does', () => {
    const money = fakeMoney();
    const holdings = money.query('holdings', null) as {
      statements: { id: string }[];
      passwords: { id: string }[];
      categories: { category: { id: string } }[];
    };
    const overview = money.query('overview', null) as {
      accounts: { id: string }[];
      groups: { id: string }[];
      stops: { id: string }[];
      who: { faces: { id: string }[] };
    };
    const list = money.query('transactions', {}) as { days: { rows: { id: string }[] }[] };
    const all = (ids: string[], letter: string) => {
      expect(ids.length).toBeGreaterThan(0);
      for (const id of ids) expect(id.startsWith(letter), `${id} begins ${letter}`).toBe(true);
    };
    all(
      overview.accounts.map((a) => a.id),
      'a',
    );
    all(
      overview.groups.map((g) => g.id),
      'g',
    );
    all(
      holdings.statements.map((s) => s.id),
      's',
    );
    all(
      overview.stops.map((s) => s.id),
      's',
    );
    all(
      holdings.passwords.map((p) => p.id),
      'w',
    );
    all(
      overview.who.faces.map((f) => f.id),
      'p',
    );
    all(
      list.days.flatMap((d) => d.rows.map((r) => r.id)),
      't',
    );
    expect(holdings.categories.map((c) => c.category.id)).not.toContain('unsorted');
  });

  it('counts payments out alone, and every transaction apart', () => {
    const payee = fakeMoney().query('payee', { id: 'psalary' }) as {
      payments: number;
      entries: number;
    };
    expect(payee.payments).toBe(0);
    expect(payee.entries).toBeGreaterThan(0);
  });

  it('shows Home this month’s three categories and the rest, and nothing while empty', () => {
    const labels = fakeMoney()
      .figure()!
      .bar!.segments.map((s) => s.label);
    expect(labels).toHaveLength(4);
    expect(labels.at(-1)).toBe('Everything else');
    expect(fakeMoney({ empty: true }).figure()).toBeNull();
  });

  it('finds a row by every word, wherever each is', () => {
    const count = (search: string) =>
      (fakeMoney().query('transactions', { search }) as { count: number }).count;
    expect(count('harbour maple')).toBeGreaterThan(0);
    expect(count('maple 32,000')).toBeGreaterThan(0);
    expect(count('maple nothing')).toBe(0);
  });

  it('writes every change in Activity, with Undo where there is one', () => {
    const money = fakeMoney();
    const written: { title: string; detail: string; item: string | null }[] = [];
    money.onRecord((e) => written.push(e));
    const done = money.act('place', { id: 'psuresh', category: 'home' });
    expect(written).toMatchObject([
      { title: 'Payee sorted', detail: 'Suresh Pillai, Home and bills', item: 'payee:psuresh' },
    ]);
    expect(done.message).toBe('Suresh Pillai is in Home and bills.');
    expect(done.undo).toBe(true);
  });

  it('speaks of Mail as the engine does, and writes a sender in Activity', () => {
    const money = fakeMoney({ mail: { allowed: true, found: 'some' }, slow: true });
    const written: { title: string; detail: string; token: string | null }[] = [];
    money.onRecord((e) => written.push(e));
    // The page shows what is under way, so these two say nothing.
    expect(money.act('mail_find', null)).toMatchObject({ message: '' });
    expect(money.act('mail_check', null)).toMatchObject({ message: '' });
    expect(written).toEqual([]);
    const sender = (on: boolean, back: string) =>
      money.act('mail_sender', { address: 'no-reply@northway.example', on, back });
    expect(sender(true, 'three')).toMatchObject({ message: 'Sender turned on.', undo: true });
    expect(sender(true, 'six').message).toBe("Sender's time changed.");
    expect(() => sender(true, 'six')).toThrow(
      expect.objectContaining({ message: 'It already goes back that far. Choose another time.' }),
    );
    expect(sender(false, 'six').message).toBe('Sender turned off.');
    expect(written.map((w) => [w.title, w.detail, !!w.token])).toEqual([
      ['Sender turned on', 'Northway', true],
      ["Sender's time changed", 'Northway', true],
      ['Sender turned off', 'Northway', true],
    ]);
  });

  it('writes what a look brought, once it is over', () => {
    const money = fakeMoney({ mail: { allowed: true, found: 'some' }, slow: true });
    const written: { title: string; detail: string; token: string | null }[] = [];
    money.onRecord((e) => written.push(e));
    money.act('mail_sender', { address: 'no-reply@northway.example', on: true, back: 'three' });
    money.settle();
    expect(written.at(-1)).toMatchObject({
      title: 'Statements from Mail',
      detail: 'Northway, 3 statements',
      token: null,
    });
  });

  it('refuses Mail’s actions as the engine does', () => {
    const refusal = (message: string) => expect.objectContaining({ message });
    const off = fakeMoney();
    for (const name of ['mail_find', 'mail_check', 'mail_sender'])
      expect(() => off.act(name, { address: 'x', on: true, back: 'new' })).toThrow(
        refusal('Turn on Get statements from Mail first.'),
      );
    expect(() =>
      fakeMoney({ mail: { allowed: true } }).act('mail_sender', {
        address: 'x',
        on: true,
        back: 'new',
      }),
    ).toThrow(refusal('That sender is not here any more.'));
  });
});
