import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { fakeEngine } from '../../test/fake-engine';
import { type FakeFolders, fakeFolders, item } from '../../test/fake-folders';
import { dialog, places, renderApp, settle } from '../../test/render';
import { registry } from '..';
import FirstRun from './FirstRun.svelte';

/** The app as it is, with the first run where Mail's list goes. */
async function firstRun(options: FakeFolders = {}, width = 1440) {
  const fake = fakeFolders(options);
  const screens = registry.map((m) =>
    m.id === 'mail'
      ? {
          ...m,
          screen: FirstRun,
          subpages: { ...m.subpages, folders: 'Folders', reading: 'Reading mail' },
        }
      : m,
  );
  const app = await renderApp({}, width, fake.engine, screens);
  await app.user.click(screen.getAllByRole('button', { name: /^Mail/ })[0]!);
  await screen.findByRole('heading', { name: 'Your mail, sorted' });
  return { ...app, ...fake };
}
const card = (name: string) => screen.findByRole('region', { name });

describe('the first run', () => {
  it('says how far reading is, what AI is sent and what never is', async () => {
    await firstRun({ left: 12 });
    const progress = await card('Progress');
    expect(progress.textContent).toContain('5 read, 12 to go.');
    const ai = await card('What AI reads');
    expect(ai.textContent).toContain(
      'Codes and password resets are recognised on your Mac and never sent',
    );
    expect(document.body.textContent).toContain('Nothing is moved, marked or deleted in Gmail');
  });

  it('shows each folder with its mail, and the unsure ones as such', async () => {
    await firstRun({ unsure: [item('u1', 'Ida Moss', 'Parcel or invoice')] });
    const banking = await card('Banking');
    expect(banking.textContent).toContain('2 mails');
    expect(banking.textContent).toContain('Water bill due');
    const unsure = await card('Not sure');
    expect(unsure.textContent).toContain('Parcel or invoice');
    expect(unsure.textContent).toContain('stay in your inbox');
    expect(screen.getByText('Nothing yet in Social.')).toBeTruthy();
  });

  it('moves a wrong one where it stands, and says what followed', async () => {
    const { user, acts } = await firstRun();
    await user.click(
      within(await card('Banking')).getByRole('button', { name: 'Change Water bill due' }),
    );
    await user.click(
      await within(dialog('Move to')).findByRole('button', { name: 'Shopping, Arriving' }),
    );
    expect(acts).toEqual([
      { name: 'move', input: { ids: ['b1'], section: 'shopping/arriving', only: false } },
    ]);
    await screen.findByText('Moved to Arriving. 3 more like it too.');
    await waitFor(async () =>
      expect((await card('Shopping')).textContent).toContain('Water bill due'),
    );
    expect((await card('Banking')).textContent).not.toContain('Water bill due');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('turns sorting on before all is read', async () => {
    const { user, acts } = await firstRun({ left: 30 });
    await card('Banking');
    await user.click(screen.getByRole('button', { name: 'Turn on sorting' }));
    await waitFor(() => expect(acts.map((a) => a.name)).toEqual(['sorting_on']));
  });
});

describe('the picker', () => {
  async function open() {
    const app = await firstRun();
    await app.user.click(
      within(await card('Travel and tickets')).getByRole('button', {
        name: 'Change Flight to Goa',
      }),
    );
    await within(dialog('Move to')).findByRole('button', { name: 'Social' });
    return app;
  }

  it('filters, and Return takes the first', async () => {
    const { user, acts } = await open();
    await user.type(within(dialog('Move to')).getByRole('searchbox'), 'paym{Enter}');
    await waitFor(() =>
      expect(acts[0]?.input).toEqual({ ids: ['t1'], section: 'banking/payments', only: false }),
    );
  });

  it('makes a new folder with the mail in it', async () => {
    const { user, acts } = await open();
    await user.click(within(dialog('Move to')).getByRole('button', { name: 'New folder' }));
    await user.type(
      within(dialog('Move to')).getByRole('textbox', { name: 'Folder name' }),
      'Trips{Enter}',
    );
    await waitFor(() =>
      expect(acts[0]).toEqual({
        name: 'folder_save',
        input: { name: 'Trips', about: '', ids: ['t1'] },
      }),
    );
  });
});

async function settings(subpage: string, options: FakeFolders = { on: true }) {
  const app = await firstRun(options);
  await app.user.click(screen.getByRole('button', { name: 'Settings' }));
  await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Mail' }));
  await app.user.click(
    within(dialog('Settings')).getByRole('button', { name: new RegExp(`^${subpage}`) }),
  );
  return { ...app, pane: () => within(dialog('Settings')) };
}

describe('managing folders', () => {
  const folder = (name: string) => within(dialog('Settings')).findByRole('region', { name });

  it('renames a folder on leaving the field, and puts back a name that is refused', async () => {
    const { user, acts } = await settings('Folders');
    const name = within(await folder('Banking')).getByRole<HTMLInputElement>('textbox', {
      name: 'Folder name',
    });
    await user.clear(name);
    await user.type(name, 'Money{Enter}');
    await waitFor(() => expect(acts[0]?.input).toMatchObject({ id: 'banking', name: 'Money' }));
    const other = within(await folder('Shopping')).getByRole<HTMLInputElement>('textbox', {
      name: 'Folder name',
    });
    await user.clear(other);
    await user.type(other, 'Money{Enter}');
    await waitFor(() => expect(other.value).toBe('Shopping'));
    await screen.findByText('Another one there has that name.');
  });

  it('says what happens to the mails before merging', async () => {
    const { user, acts } = await settings('Folders');
    await user.click(
      within(await folder('Shopping')).getByRole('button', { name: 'Merge or remove Shopping' }),
    );
    await user.click(
      within(await folder('Shopping')).getByRole('button', { name: 'Travel and tickets' }),
    );
    // A folder without sections cannot take one with them in it away from it.
    const confirm = screen.getByRole('dialog', { name: /Merge Shopping into Travel and tickets/ });
    expect(confirm.textContent).toContain('Its 2 mails move to Travel and tickets');
    expect(confirm.textContent).toContain('Nothing changes in Gmail. You can undo this.');
    expect(acts).toEqual([]);
    await settle();
    await user.click(within(confirm).getByRole('button', { name: 'Merge' }));
    await waitFor(() =>
      expect(acts[0]).toEqual({
        name: 'folder_merge',
        input: { from: 'shopping', into: 'travel' },
      }),
    );
    await waitFor(() =>
      expect(within(dialog('Settings')).queryByRole('region', { name: 'Shopping' })).toBeNull(),
    );
  });

  it('removes an empty folder after saying that no mail moves', async () => {
    const { user, acts } = await settings('Folders');
    await user.click(within(await folder('Social')).getByRole('button', { name: 'Remove Social' }));
    const confirm = screen.getByRole('dialog', { name: 'Remove Social?' });
    expect(confirm.textContent).toContain('none moves');
    await settle();
    await user.click(within(confirm).getByRole('button', { name: 'Remove' }));
    await waitFor(() => expect(acts[0]?.name).toBe('folder_remove'));
  });

  it('moves a folder down and hides it at once', async () => {
    const { user, acts } = await settings('Folders');
    await user.click(
      within(await folder('Banking')).getByRole('button', { name: 'Move Banking down' }),
    );
    await waitFor(() =>
      expect(acts[0]?.input).toEqual({ id: 'banking', parent: null, before: 'travel' }),
    );
    await settle();
    await user.click(within(await folder('Banking')).getByRole('button', { name: 'Hide Banking' }));
    await waitFor(async () => expect((await folder('Banking')).textContent).toContain('hidden'));
  });

  it('shows what would move into a new folder, each with a tick', async () => {
    const { user, acts, pane } = await settings('Folders', {
      on: true,
      preview: {
        Trips: [
          item('t1', 'Kite Air', 'Flight to Goa'),
          item('s1', 'Fern Store', 'Lamp on its way'),
        ],
      },
    });
    await user.click(await pane().findByRole('button', { name: 'Add folder' }));
    await user.type(pane().getByRole('textbox', { name: 'Name' }), 'Trips');
    await user.click(
      await pane().findByRole('checkbox', { name: /Lamp on its way/ }, { timeout: 3000 }),
    );
    expect(pane().getByText('1 mail would move')).toBeTruthy();
    await user.click(pane().getByRole('button', { name: 'Create folder' }));
    await waitFor(() => expect(acts[0]?.input).toEqual({ name: 'Trips', about: '', ids: ['t1'] }));
  });

  it('says without any to show that new mail will be sorted by the sentence', async () => {
    const { user, pane } = await settings('Folders');
    await user.click(await pane().findByRole('button', { name: 'Add folder' }));
    await user.type(pane().getByRole('textbox', { name: 'Name' }), 'Trips');
    await pane().findByText(
      'No mail to move now. New mail will be sorted by this sentence.',
      {},
      { timeout: 3000 },
    );
  });
});

describe('reading mail', () => {
  it('turns sorting off and on, saying that nothing is lost', async () => {
    const { user, acts, pane } = await settings('Reading mail');
    const sort = pane().getByRole('switch', { name: 'Sort mail into folders' });
    await waitFor(() => expect(sort.getAttribute('aria-checked')).toBe('true'));
    expect(pane().getByText(/Nothing is lost/)).toBeTruthy();
    await user.click(sort);
    await waitFor(() => expect(acts[0]?.name).toBe('sorting_off'));
    await waitFor(() => expect(sort.getAttribute('aria-checked')).toBe('false'));
  });

  it('leads to the AI settings when none is set up', async () => {
    const { user, pane } = await settings('Reading mail');
    await user.click(await pane().findByRole('button', { name: 'Set up AI' }));
    await pane().findByRole('heading', { name: 'AI' });
  });

  it('lists the senders never sent, and adds and removes by address', async () => {
    const { user, acts, pane } = await settings('Reading mail', {
      on: true,
      kept: ['news@example.org'],
    });
    await user.click(await pane().findByRole('button', { name: 'Remove news@example.org' }));
    await pane().findByText(/^None\./);
    await settle();
    const field = pane().getByRole('textbox', { name: "Sender's address" });
    await user.type(field, 'not an address{Enter}');
    expect(pane().getByRole('alert').textContent).toBe('Enter a full email address.');
    await user.clear(field);
    await user.type(field, 'hr@example.com{Enter}');
    await pane().findByRole('button', { name: 'Remove hr@example.com' });
    expect(acts.map((a) => a.input)).toEqual([
      { address: 'news@example.org', on: false },
      { address: 'hr@example.com', on: true },
    ]);
  });

  it('keeps each switch in one place', async () => {
    const { pane } = await settings('Reading mail');
    await pane().findByRole('switch', { name: "Show senders' icons" });
    expect(pane().getAllByRole('switch', { name: 'Read mail with AI to sort it' })).toHaveLength(1);
  });
});

describe('the Codes section', () => {
  it('is offered neither to move, merge nor remove, nor is the folder that holds it', async () => {
    const { pane } = await settings('Folders', { on: true, codes: true });
    const accounts = within(await pane().findByRole('region', { name: 'Accounts' }));
    expect(accounts.getByRole('button', { name: 'Move or merge Notices' })).toBeTruthy();
    expect(accounts.queryByRole('button', { name: 'Move or merge Codes' })).toBeNull();
    expect(
      accounts.queryByRole('button', { name: /^(Merge or remove|Remove) Accounts/ }),
    ).toBeNull();
  });
});

describe('a sender kept from AI', () => {
  async function summaryOf(summary: string) {
    const engine = fakeEngine({
      modules: ['mail'],
      mail: {
        records: {
          m1: { section: 'people', who: 'Ada Vale', headline: 'Lunch', summary, keptFromAi: true },
        },
      },
    });
    const { user } = await renderApp({}, 1440, engine);
    await user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    await user.click((await screen.findAllByRole('button', { name: /^People/ }))[0]!);
    return screen.findByRole('complementary', { name: 'Summary' });
  }

  it('is not said to have been kept from it, once AI has read the mail', async () => {
    const panel = await summaryOf('Lunch on Friday, she asks.');
    await waitFor(() => expect(panel.textContent).toContain('From now on not sent to AI'));
  });

  it('was never sent, where AI never read it', async () => {
    const panel = await summaryOf('');
    await waitFor(() => expect(panel.textContent).toContain('Not sent to AI: you keep'));
  });
});
