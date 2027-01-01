import { describe, expect, it } from 'vitest';
import {
  began,
  duration,
  elapsed,
  fetching,
  idleSaid,
  lastSaid,
  linksOnly,
  runSaid,
  searchedSaid,
} from './mail-words';
import type { MoneyMail, MoneySender } from './types';

const mail = (...senders: Partial<MoneySender>[]) =>
  ({ senders: senders.map((s) => ({ state: 'on', fetched: 0, left: 0, ...s })) }) as MoneyMail;
const with_ = (more: Partial<MoneyMail>) => ({ ...mail(), ...more }) as MoneyMail;

describe('how the fetching is said', () => {
  // `fetched` is every file a sender ever brought, so it says nothing of this look.
  it('counts what is still to come, whatever came before', () => {
    expect(fetching(mail({ fetched: 36, left: 2 }))).toBe('Fetching, 2 files left');
    expect(fetching(mail({ left: 1 }, { fetched: 5, left: 3 }))).toBe('Fetching, 4 files left');
  });

  it('says one file where one is left', () => {
    expect(fetching(mail({ fetched: 30, left: 1 }))).toBe('Fetching, 1 file left');
  });

  it('leaves out a sender that is off', () => {
    expect(fetching(mail({ left: 2 }, { state: 'off', left: 9 }))).toBe('Fetching, 2 files left');
  });

  it('says it is looking while nothing is listed yet', () => {
    expect(fetching(mail({ fetched: 4 }))).toBe('Looking for new statements');
  });
});

describe('what is under way', () => {
  const run = { at: 7, of: 16, started: '2026-12-26T09:00', seconds: 12 };

  it('says which sender is being checked', () => {
    expect(runSaid(with_({ run }))).toBe('Checking sender 7 of 16');
  });

  it('says only files are left where no run is told of', () => {
    expect(runSaid(with_({ run: null }))).toBe('Looking for new statements');
  });

  it('names no sender where there is none to count', () => {
    const none = { ...run, at: 0, of: 0 };
    expect(runSaid(with_({ run: none }))).toBe('Looking for new statements');
  });

  it('counts from one moment on, however often and roughly the engine tells', () => {
    // Told 7.9 s as 7, and two seconds later 9.9 s as 9: that is the same moment.
    const first = began(null, { started: 'a', seconds: 7 }, 10_000);
    expect(elapsed(first.at, 10_000)).toBe(7);
    const next = began(first, { started: 'a', seconds: 9 }, 12_000);
    expect(next.at).toBe(first.at);
    // Later told more than was counted: the count was behind.
    expect(began(first, { started: 'a', seconds: 10 }, 12_000).at).toBe(2000);
    // An answer on its way for a moment sets nothing back.
    expect(began(first, { started: 'a', seconds: 9 }, 12_900).at).toBe(first.at);
  });

  it('takes the word of the engine where a run stood still, and for another run', () => {
    const first = began(null, { started: 'a', seconds: 90 }, 100_000);
    expect(began(first, { started: 'a', seconds: 90 }, 130_000).at).toBe(40_000);
    expect(began(first, { started: 'b', seconds: 0 }, 100_500).at).toBe(100_500);
  });

  it('is never less than nothing', () => {
    expect(elapsed(9000, 8500)).toBe(0);
    expect(elapsed(1000, 8500)).toBe(7);
  });
});

describe('how the last check is said', () => {
  const checked = '2026-12-26T15:37';
  const said = (more: Partial<MoneyMail>, today = '2026-12-26') =>
    idleSaid(with_({ checked, ...more }), today);

  it('says when, how long it took and what it brought', () => {
    expect(said({ last: { seconds: 150, statements: 1 } })).toBe(
      'Last checked today 15:37 · took 2 min 30 s · 1 new statement',
    );
    expect(said({ last: { seconds: 41, statements: 0 } })).toBe(
      'Last checked today 15:37 · took 41 s · no new statements',
    );
  });

  it('says the day where it was not today, and less where less is told', () => {
    expect(said({ last: null }, '2026-12-27')).toBe('Last checked 26 Dec 15:37');
    expect(said({ checked: null, senders: mail({}).senders })).toBe('Not checked yet');
    expect(said({ checked: null, senders: [] })).toBe('No senders approved yet');
  });

  it('leaves out seconds that are none', () => {
    expect(duration(120)).toBe('2 min');
  });
});

describe('how the last search is said', () => {
  const at = '2026-12-26T16:54';

  it.each([
    [0, false, 'Last searched today 16:54 · no new senders'],
    [1, false, 'Last searched today 16:54 · 1 new sender'],
    [2, false, 'Last searched today 16:54 · 2 new senders'],
    [2, true, 'Last searched today 16:54 · ran out of time · 2 new senders'],
    [0, true, 'Last searched today 16:54 · ran out of time · no new senders'],
  ])('says %i found, out of time %s', (found, late, said) => {
    expect(searchedSaid({ at, found, late }, '2026-12-26')).toBe(said);
  });

  it('says the day where it was not today', () => {
    expect(searchedSaid({ at, found: 0, late: false }, '2026-12-27')).toBe(
      'Last searched 26 Dec 16:54 · no new senders',
    );
  });
});

describe('a sender', () => {
  const sender = (more: Partial<MoneySender>) =>
    ({
      state: 'on',
      back: 'all',
      mails: 3,
      withoutFile: 0,
      to: '2026-12-02',
      ...more,
    }) as MoneySender;

  it('says the last statement and how far back', () => {
    expect(lastSaid(sender({ latest: '2026-01-01' }), '2026-12-26')).toBe(
      'Last statement 1 Jan · All time',
    );
    expect(lastSaid(sender({ latest: null, state: 'new' }), '2027-01-01')).toBe(
      'Last statement 2 Dec 2026',
    );
  });

  it('says one that only links has no file', () => {
    const links = sender({ state: 'new', withoutFile: 3 });
    expect(linksOnly(links)).toBe(true);
    expect(lastSaid(links, '2026-12-26')).toBe('Last mail 2 Dec · links only');
  });
});
