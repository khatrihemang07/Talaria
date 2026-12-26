import { describe, expect, it } from 'vitest';
import type { Drafts } from '../../lib/modules/types';
import type { Conversation, Message } from './adapter';
import { putBack } from './edit';

const box = (start: Record<string, string>) => {
  const kept = new Map(Object.entries(start));
  const drafts = {
    get: (key: string) => kept.get(key),
    set: (key: string, value: string | undefined) => {
      if (value === undefined) kept.delete(key);
      else kept.set(key, value);
    },
  } as Drafts;
  return { kept, drafts };
};
const held = { id: 'm1', text: 'Thanks', to: [{ name: 'Alice', address: 'alice@example.com' }] };
const mail = { id: 'm1', subject: 'Lunch' } as Conversation;

async function edit(start: Record<string, string>) {
  const { kept, drafts } = box(start);
  const discarded: string[] = [];
  const done = await putBack(
    drafts,
    async (name) => void discarded.push(name),
    mail,
    held as Message,
  );
  return { done, discarded, kept };
}

describe('editing a mail that was taken back', () => {
  it('never discards it because another mail being written says the same words', async () => {
    const { done, discarded, kept } = await edit({
      'mail:new:mail:to': 'bob@example.com',
      'mail:new:mail:subject': 'File',
      'mail:new:mail:body': 'Thanks for the file',
    });
    expect(done).toBe(false);
    expect(discarded).toEqual([]);
    expect(kept.get('mail:new:mail:to')).toBe('bob@example.com');
  });

  it('knows its own words are there already, also when added to', async () => {
    const own = { 'mail:new:mail:to': 'alice@example.com', 'mail:new:mail:subject': 'Lunch' };
    expect((await edit({ ...own, 'mail:new:mail:body': 'Thanks' })).done).toBe(true);
    expect((await edit({ ...own, 'mail:new:mail:body': 'Thanks\n\nSam' })).done).toBe(true);
    expect((await edit({ ...own, 'mail:new:mail:body': 'Thanksgiving' })).done).toBe(false);
  });

  it('fills an empty form and then discards the copy', async () => {
    const { done, discarded, kept } = await edit({});
    expect(done).toBe(true);
    expect(discarded).toEqual(['discard_unsent']);
    expect(kept.get('mail:new:mail:body')).toBe('Thanks');
  });
});
