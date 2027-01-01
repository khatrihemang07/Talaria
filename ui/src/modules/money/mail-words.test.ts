import { describe, expect, it } from 'vitest';
import {
  duration,
  fetching,
  idleSaid,
  lastSaid,
  linksOnly,
  type Mail,
  runSaid,
  startOf,
} from './mail-words';

type Sender = Mail['senders'][number];
const mail = (...senders: Partial<Sender>[]) =>
  ({ senders: senders.map((s) => ({ state: 'on', fetched: 0, left: 0, ...s })) }) as Mail;
const with_ = (more: Partial<Mail>) => ({ ...mail(), ...more }) as Mail;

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
  const run = { at: 7, of: 16, started: '2026-12-26T09:00' };

  it('says which sender is being checked', () => {
    expect(runSaid(with_({ busy: 'fetching', run }))).toBe('Checking sender 7 of 16');
  });

  it('says only files are left where no run is told of', () => {
    expect(runSaid(with_({ busy: 'fetching', run: null }))).toBe('Looking for new statements');
  });

  it('says a search for senders, alone or after a check', () => {
    const searching = 'Searching your mail for new senders';
    expect(runSaid(with_({ busy: 'finding' }))).toBe(searching);
    expect(runSaid(with_({ busy: 'newcomers' }))).toBe(searching);
  });

  it('counts from when the run was first seen, and anew for another', () => {
    expect(startOf('a', 1000)).toBe(1000);
    expect(startOf('a', 9000)).toBe(1000);
    expect(startOf('b', 9000)).toBe(9000);
    expect(startOf(null, 9500)).toBe(9500);
    expect(startOf('b', 9900)).toBe(9900);
  });
});

describe('how the last check is said', () => {
  const checked = '2026-12-26T15:37';
  const said = (more: Partial<Mail>, today = '2026-12-26') =>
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
    expect(said({ checked: null })).toBe('Not checked yet');
  });

  it('leaves out seconds that are none', () => {
    expect(duration(120)).toBe('2 min');
  });
});

describe('a sender', () => {
  const sender = (more: Partial<Sender>) =>
    ({
      state: 'on',
      back: 'all',
      mails: 3,
      withoutFile: 0,
      to: '2026-12-02',
      ...more,
    }) as Sender;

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
