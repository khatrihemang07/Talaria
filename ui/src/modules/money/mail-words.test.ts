import { describe, expect, it } from 'vitest';
import { fetching } from './mail-words';
import type { MoneyMail, MoneySender } from './types';

const mail = (...senders: Partial<MoneySender>[]) =>
  ({ senders: senders.map((s) => ({ state: 'on', fetched: 0, left: 0, ...s })) }) as MoneyMail;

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
