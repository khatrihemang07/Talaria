/** The list is asked for beside the overview wherever its month can be told beforehand. */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { viewOf } from './view';

let load: typeof import('./adapter').load;
// What an earlier test has seen is not this one's.
beforeEach(async () => {
  vi.resetModules();
  ({ load } = await import('./adapter'));
});

/** A query that answers only when told to, the overview showing `month`. */
function held() {
  const asked: { name: string; month?: string; answer: () => void }[] = [];
  let month = '2026-11';
  const query = (name: string, input?: unknown) =>
    new Promise<unknown>((resolve) => {
      const given = (input ?? {}) as { month?: string };
      const answer = () =>
        resolve(
          name === 'overview'
            ? { month: { month: given.month ?? month } }
            : { days: [], next: null },
        );
      asked.push({ name, month: given.month, answer });
    });
  const names = () => asked.map((a) => `${a.name} ${a.month ?? '-'}`);
  return { asked, query, names, shows: (next: string) => (month = next) };
}

/** Answers whatever is asked until the reading is done. */
async function answered<T>(reading: Promise<T>, asked: { answer: () => void }[]) {
  let done = false;
  const result = reading.finally(() => {
    done = true;
  });
  while (!done) {
    for (const a of asked) a.answer();
    await new Promise((r) => setTimeout(r, 0));
  }
  return result;
}

const view = (state: object) => ({
  filter: '',
  pages: 1,
  state: { place: 'transactions', ...state },
});

describe('reading Transactions’ list', () => {
  it.each([
    [{ tmonth: '2026-09' }, '2026-09'],
    [{ tmonth: '' }, '-'],
    [{ search: 'rent' }, '-'],
    [{ tmonth: '', payee: 'p1' }, '-'],
  ])('asks beside the overview when %o says which month', (state, month) => {
    const { query, names } = held();
    void load(query, view(state));
    expect(names()).toEqual(['overview -', `transactions ${month}`]);
  });

  it('asks beside the overview for the month seen before', async () => {
    const { asked, query, names } = held();
    await answered(load(query, { filter: '', pages: 1 }), asked);
    asked.length = 0;
    void load(query, view({}));
    expect(names()).toEqual(['overview -', 'transactions 2026-11']);
  });

  it('asks again when the overview turns out to show another month', async () => {
    const { asked, query, names, shows } = held();
    await answered(load(query, view({})), asked);
    asked.length = 0;
    shows('2026-12');
    const data = await answered(load(query, view({})), asked);
    expect(names()).toEqual(['overview -', 'transactions 2026-11', 'transactions 2026-12']);
    expect(JSON.parse(data.asked)).toEqual({ month: '2026-12' });
  });

  it('asks for the month chosen on Overview beside it', () => {
    const { query, names } = held();
    void load(query, view({ month: '2026-08' }));
    expect(names()).toEqual(['overview 2026-08', 'transactions 2026-08']);
  });
});

describe('reading the other places', () => {
  it('takes a remembered Every month to Analysis, which has it', () => {
    const { query, names } = held();
    const answered = load(query, view({ place: 'monthly' }));
    answered.catch(() => {});
    expect(names()).toEqual(['overview -', 'analysis -', 'monthly -']);
    expect(viewOf({ place: 'monthly' }).place).toBe('analysis');
    expect(viewOf({ place: 'transactions', from: 'monthly' }).from).toBe('analysis');
  });

  it('asks for a chosen day’s balances beside the overview', () => {
    const { query, names } = held();
    void load(query, view({ place: 'balances', day: '2026-08-31' }));
    expect(names()).toEqual(['overview -', 'balances -']);
  });

  it('asks as of today where the month on Overview has not ended', async () => {
    const asked: unknown[] = [];
    const query = async (name: string, input?: unknown) => {
      if (name === 'overview') return { month: { month: '2026-12' } };
      asked.push(input);
      return { day: (input as { day: string }).day, today: '2026-12-26' };
    };
    const data = await load(query, view({ place: 'balances' }));
    expect(asked).toEqual([{ day: '2026-12-31' }, { day: '2026-12-26' }]);
    expect(data.balancesOf).toBe('2026-12-31');
  });
});

describe('reading Analysis', () => {
  it('shows Net balance where the account chosen for it has gone', async () => {
    const { ApiError } = await import('../../lib/client/client');
    const asked: unknown[] = [];
    const query = async (name: string, input?: unknown) => {
      if (name === 'overview') return { month: null };
      if (name === 'monthly') return {};
      asked.push(input);
      if ((input as { account?: string }).account)
        throw new ApiError('validation', 'That account is not here.');
      return { choices: [] };
    };
    await load(query, view({ place: 'analysis', of: 'a9' }));
    expect(asked).toEqual([{ account: 'a9' }, { account: undefined }]);
  });
});
