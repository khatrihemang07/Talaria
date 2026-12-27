/** Nothing in Gmail's inbox is out of sight: every count the inbox shows leads to its mails. */
import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { fakeEngine } from '../../test/fake-engine';
import { type FakeMail, mailThread } from '../../test/fake-mail';
import { mailRow, places, renderApp } from '../../test/render';

const ids = (letter: string, n: number) => Array.from({ length: n }, (_, i) => `${letter}${i + 1}`);
const threadsOf = (all: string[]) =>
  all.map((id) => mailThread(id, `From ${id}`, `Subject ${id}.`));

async function inMail(mail: FakeMail) {
  const engine = fakeEngine({ modules: ['mail'], mail });
  const app = await renderApp({}, 1440, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
  await screen.findByRole('heading', { level: 2, name: 'Inbox' });
  return app;
}
const region = (name: string) => screen.getByRole('region', { name });
const has = (id: string) => document.querySelector(`[data-item="${id}"]`);

const waiting = ids('w', 8);
const unsorted = ids('u', 7);

describe('what waits', () => {
  it('to be read has a way to all of it, with the usual rows', async () => {
    const app = await inMail({
      threads: threadsOf(waiting),
      unreadYet: { ids: waiting, waiting: 8 },
      page: 5,
    });
    await app.user.click(
      within(region('Still being read')).getByRole('button', { name: 'Show all 8' }),
    );
    await screen.findByRole('heading', { level: 2, name: 'Still being read' });
    await waitFor(() => expect(mailRow(/Subject w1\./)).toBeTruthy());
    const row = mailRow(/Subject w1\./).closest<HTMLElement>('.f-row')!;
    expect(within(row).getByRole('button', { name: 'Archive' })).toBeTruthy();
    expect(within(row).getByRole('button', { name: 'Move' })).toBeTruthy();
    expect(has('w8')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(has('w8')).toBeTruthy());
  });

  it('unsorted, while AI does not read, stands apart with a way to all of it', async () => {
    const app = await inMail({
      threads: threadsOf(unsorted),
      unsortedYet: { ids: unsorted, unsorted: 41 },
    });
    const group = region('Not sorted');
    expect(group.textContent).toContain('Not sorted, 41');
    expect(group.querySelectorAll('.f-row')).toHaveLength(5);
    await app.user.click(within(group).getByRole('button', { name: 'Show all 41' }));
    await screen.findByRole('heading', { level: 2, name: 'Not sorted' });
    await waitFor(() => expect(has('u7')).toBeTruthy());
  });
});

describe('hidden folders', () => {
  it('have one quiet row that leads to their mail', async () => {
    const app = await inMail({
      threads: threadsOf(['a', 'b', 'c']),
      records: { a: { section: 'people' }, b: { section: 'people' }, c: { section: 'people' } },
      hidden: ['people'],
    });
    await app.user.click(screen.getByRole('button', { name: '3 mails in hidden folders' }));
    await screen.findByRole('heading', { level: 2, name: 'People' });
    await waitFor(() => expect(has('c')).toBeTruthy());
  });
});

describe('with sorting off', () => {
  const all = ids('p', 7);

  it('the plain list is complete, a page at a time, and never called empty', async () => {
    const app = await inMail({ threads: threadsOf(all), sorting: false, turnedOff: true, page: 5 });
    await waitFor(() => expect(has('p1')).toBeTruthy());
    expect(has('p7')).toBeNull();
    expect(screen.queryByText('Your inbox is empty')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(has('p7')).toBeTruthy());
  });
});

describe('every count in the inbox', () => {
  it('has a way to its mails', async () => {
    const unsure = ids('s', 4);
    const threads = threadsOf([...waiting, ...unsorted, ...unsure, 'n', 'f', 'h']);
    await inMail({
      threads,
      records: {
        n: { section: 'jobs/to-do', need: { why: 'job', say: 'Do it' } },
        f: { section: 'social' },
        h: { section: 'people' },
      },
      hidden: ['people'],
      cap: 2,
      unreadYet: { ids: waiting, waiting: 8 },
      unsortedYet: { ids: unsorted, unsorted: 7 },
    });
    expect(mailRow(/Subject n\./)).toBeTruthy();
    expect(
      within(region('Not sure where this goes')).getByRole('button', { name: 'Show all 4' }),
    ).toBeTruthy();
    expect(
      within(region('Still being read')).getByRole('button', { name: 'Show all 8' }),
    ).toBeTruthy();
    expect(within(region('Not sorted')).getByRole('button', { name: 'Show all 7' })).toBeTruthy();
    const folders = region('Folders');
    expect(within(folders).getByRole('button', { name: /^Jobs 1/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: '1 mail in hidden folders' })).toBeTruthy();
    // Nothing that counts is without a button.
    for (const head of document.querySelectorAll('.f-list section .f-h')) {
      const counted = /\d/.test(head.textContent ?? '');
      if (counted) expect(head.closest('section')!.querySelector('button')).not.toBeNull();
    }
  });
});

describe('a section with more than a page', () => {
  const many = ids('m', 7);

  it.each([
    ['People', 'people'],
    ['Banking', 'banking/to-pay'],
  ])('says how many more, and shows them: %s', async (name, section) => {
    const records = Object.fromEntries(many.map((id) => [id, { section }]));
    const app = await inMail({ threads: threadsOf(many), records, sectionPage: 3 });
    const side = within(screen.getByRole('navigation', { name: 'Mail places' }));
    await app.user.click(side.getByRole('button', { name: new RegExp(`^${name}`) }));
    await waitFor(() => expect(has('m1')).toBeTruthy());
    expect(has('m4')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Show 4 more' }));
    await waitFor(() => expect(has('m4')).toBeTruthy());
    await app.user.click(await screen.findByRole('button', { name: 'Show 1 more' }));
    await waitFor(() => expect(has('m7')).toBeTruthy());
    expect(has('m1')).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^Show \d+ more/ })).toBeNull();
  });
});
