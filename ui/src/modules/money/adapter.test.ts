/** What is asked of the engine for each place, and what is done where it refuses. */
import { describe, expect, it } from 'vitest';
import type { ErrorCode } from '../../lib/client/bindings';
import { ApiError } from '../../lib/client/client';
import { fakeMoney } from '../../test/fake-money';
import { load } from './adapter';
import type { MoneyList } from './types';

type Asked = [string, unknown];
/** The fake engine, ten rows to a page, which refuses what `refuse` says it does. */
function engine(
  refuse: (name: string, input: Record<string, unknown>) => ErrorCode | undefined = () => undefined,
) {
  const money = fakeMoney({ page: 10 });
  const asked: Asked[] = [];
  const query = async (name: string, input?: unknown) => {
    asked.push([name, input]);
    const code = refuse(name, (input ?? {}) as Record<string, unknown>);
    if (code) throw new ApiError(code, 'Refused.');
    try {
      return money.query(name, input);
    } catch (error) {
      const said = error as { code: ErrorCode; message: string };
      throw new ApiError(said.code, said.message);
    }
  };
  const of = (name: string) => asked.filter((a) => a[0] === name).map((a) => a[1]);
  const dates = (input: object) =>
    (money.query('transactions', input) as MoneyList).days.map((d) => d.date);
  return { query, of, dates, names: () => asked.map((a) => a[0]).sort() };
}
const read = (query: Parameters<typeof load>[0], state: object, pages = 1) =>
  load(query, { filter: '', pages, state });
const daysOf = (data: { list: MoneyList | null }) => data.list!.days.map((d) => d.date);
/** Every date the engine has, newest first, as one page. */
const everyDate = () =>
  (fakeMoney({ page: 10_000 }).query('transactions', {}) as MoneyList).days.map((d) => d.date);

describe('what each place reads', () => {
  it.each([
    [{}, ['analysis', 'monthly', 'overview']],
    [{ place: 'transactions' }, ['overview', 'transactions']],
    [{ place: 'accounts' }, ['balances', 'overview']],
    [{ place: 'accounts', open: 'abank' }, ['account', 'overview', 'transactions']],
  ])('for %o', async (state, names) => {
    const fake = engine();
    await read(fake.query, state);
    expect(fake.names()).toEqual(names);
  });
});

describe('the list', () => {
  it('shows the pages asked for, older below, no day twice', async () => {
    const fake = engine();
    const data = await read(fake.query, { place: 'transactions' }, 3);
    expect(fake.of('transactions')).toHaveLength(3);
    const all = everyDate();
    expect(daysOf(data)).toEqual(all.slice(0, daysOf(data).length));
    expect(daysOf(data).length).toBeGreaterThan(fake.dates({}).length);
    expect(data.list!.prev).toBeNull();
    expect(data.list!.next).toBe(daysOf(data).at(-1));
  });

  it('starts with the newest day of the month jumped to', async () => {
    const fake = engine();
    const data = await read(fake.query, { place: 'transactions', at: '2026-09' });
    expect(fake.of('transactions')).toEqual([{ after: '2026-10-01' }]);
    expect(daysOf(data)[0]!.slice(0, 7)).toBe('2026-09');
    expect(data.list!.prev).toBe(daysOf(data)[0]);
  });

  it('adds newer days above a jump, in order and without a gap', async () => {
    const fake = engine();
    const jumped = await read(fake.query, { place: 'transactions', at: '2026-09' });
    const data = await read(fake.query, { place: 'transactions', at: '2026-09', up: 2 }, 2);
    const all = everyDate();
    const from = all.indexOf(daysOf(data)[0]!);
    expect(daysOf(data)).toEqual(all.slice(from, from + daysOf(data).length));
    expect(from).toBeLessThan(all.indexOf(daysOf(jumped)[0]!));
    expect(daysOf(data)).toContain(daysOf(jumped)[0]);
    expect(data.list!.prev).toBe(daysOf(data)[0]);
    // The month bar is of everything, whatever the page.
    expect(data.list!.months).toEqual(jumped.list!.months);
    expect(data.list!.months[0]!.month).toBe('2026-12');
  });

  it('asks for everything where the filter is refused', async () => {
    const fake = engine((_name, input) => (input.search ? 'validation' : undefined));
    const data = await read(fake.query, { place: 'transactions', search: 'rent', at: '2026-09' });
    expect(fake.of('transactions')).toEqual([{ search: 'rent', after: '2026-10-01' }, {}]);
    expect(daysOf(data)[0]).toBe('2026-12-24');
    // It still counts as the answer to what was asked, so that it is shown.
    expect(JSON.parse(data.asked)).toEqual([{ search: 'rent' }, '2026-09']);
  });

  it('keeps to the account whose page is open where its filter is refused', async () => {
    const fake = engine((_name, input) => (input.search ? 'validation' : undefined));
    await read(fake.query, { place: 'accounts', open: 'abank', search: 'rent' });
    expect(fake.of('transactions')).toEqual([
      { account: 'abank', search: 'rent' },
      { account: 'abank' },
    ]);
  });

  it('does not ask the same refused question twice', async () => {
    const fake = engine((name) => (name === 'transactions' ? 'validation' : undefined));
    await expect(read(fake.query, { place: 'transactions' })).rejects.toThrow('Refused.');
    expect(fake.of('transactions')).toHaveLength(1);
  });
});

describe('an account’s page', () => {
  it('is left empty where the account has gone, and the rest is read', async () => {
    const fake = engine();
    const data = await read(fake.query, { place: 'accounts', open: 'a9' });
    expect(data.account).toBeNull();
    expect(data.list!.days).toEqual([]);
    expect(data.overview).not.toBeNull();
  });

  it('falls back to twelve months where its period is refused', async () => {
    const fake = engine((name, input) =>
      name === 'account' && input.kind ? 'validation' : undefined,
    );
    const data = await read(fake.query, { place: 'accounts', open: 'abank', aperiod: 'three' });
    expect(fake.of('account')).toEqual([{ id: 'abank', kind: 'three' }, { id: 'abank' }]);
    expect(data.account!.kind).toBe('twelve');
    expect(JSON.parse(data.accountOf)).toEqual({ id: 'abank', kind: 'three' });
  });

  it('fails where the engine fails', async () => {
    const fake = engine((name) => (name === 'account' ? 'internal' : undefined));
    await expect(read(fake.query, { place: 'accounts', open: 'abank' })).rejects.toThrow(
      'Refused.',
    );
  });
});

describe('Accounts and Analysis', () => {
  it('shows today where the chosen day is refused', async () => {
    const fake = engine((_name, input) => (input.day ? 'validation' : undefined));
    const data = await read(fake.query, { place: 'accounts', day: '2026-08-31' });
    expect(fake.of('balances')).toEqual([{ day: '2026-08-31' }, {}]);
    expect(data.balances!.day).toBe('2026-12-26');
    expect(data.balancesOf).toBe('2026-08-31');
  });

  it('shows Net balance where the account chosen for it has gone', async () => {
    const fake = engine();
    const data = await read(fake.query, { of: 'a9' });
    expect(fake.of('analysis')).toEqual([{ account: 'a9' }, {}]);
    expect(data.analysis!.kind).toBe('this_month');
  });
});
