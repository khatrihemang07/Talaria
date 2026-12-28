/** Settings, AI: connections to AI, shared by every module. */
import { readFileSync } from 'node:fs';
import { cleanup, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import type { AiRequestRow, AiUsageView } from '../lib/client/bindings';
import { createClient } from '../lib/client/client';
import { App } from '../shell/store.svelte';
import { applyJob } from '../test/fake-apply';
import { type FakeAi, type FakeOptions, fakeEngine, PHONE } from '../test/fake-engine';
import { dialog, renderApp } from '../test/render';

const WORK = {
  id: 'c1',
  name: 'Work server',
  target: { kind: 'endpoint' as const, address: 'https://example.com/v1', model: 'small' },
  hasKey: true,
};
const LAPTOP = {
  id: 'c2',
  name: 'Claude',
  target: { kind: 'tool' as const, tool: 'claude' as const, model: null, token_file: null },
};

async function ai(options: FakeOptions = {}, width = 1440) {
  const app = await renderApp(options, width);
  if (width < 700) {
    await app.user.click(screen.getByRole('button', { name: 'More' }));
    await app.user.click(screen.getByRole('menuitem', { name: 'Settings' }));
  } else await app.user.click(screen.getByRole('button', { name: 'Settings' }));
  await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'AI' }));
  const pane = within(dialog('Settings'));
  await pane.findByRole('heading', { name: 'Connections' });
  return { ...app, pane };
}
type Page = Awaited<ReturnType<typeof ai>>;
const withAi = (ai_: FakeAi, more: FakeOptions = {}) => ai({ ai: ai_, ...more });
const sent = (app: Page, method: string) =>
  app.engine.calls.filter((c) => c.method === method).map((c) => c.params);
const card = (app: Page, name: string) =>
  within(app.pane.getByRole('group', { name: new RegExp(`^${name}`) }));
const text = () => dialog('Settings').textContent?.replace(/\s+/g, ' ') ?? '';
const field = (app: Page, name: string) => app.pane.getByLabelText(name) as HTMLInputElement;
const openForm = (app: Page) =>
  app.user.click(app.pane.getByRole('button', { name: 'Add connection' }));
const focused = () => document.activeElement;

describe('the AI page', () => {
  it('sits after Appearance and says what AI is for when there is nothing yet', async () => {
    const app = await ai();
    const panes = app.pane.getAllByRole('button').map((b) => b.textContent?.trim());
    expect(panes[panes.indexOf('Appearance') + 1]).toBe('AI');
    expect(text()).toContain(
      'Modules can use AI once you add a connection. Talaria works without one.',
    );
    expect(text()).toContain(
      'To only write an answer, Claude and Codex get no tools; Command Code may still read files on this Mac while it answers. Filling forms and reading repositories need Claude.',
    );
    expect(text()).toContain('With full access, a tool can run commands on this Mac as you.');
    expect(app.pane.queryByRole('heading', { name: 'Found on this Mac' })).toBeNull();
  });

  it('is found by searching settings', async () => {
    const app = await ai();
    await app.user.type(app.pane.getByRole('searchbox'), 'add conn');
    await app.user.click(app.pane.getByRole('button', { name: /Add connection.*AI/ }));
    await waitFor(() =>
      expect(focused()).toBe(app.pane.getByRole('button', { name: 'Add connection' })),
    );
  });

  it('describes each connection and how it last did', async () => {
    const app = await withAi({
      connections: [
        WORK,
        {
          id: 'c2',
          name: 'Home account',
          target: { kind: 'tool', tool: 'claude', model: null, token_file: '~/token' },
          status: { state: 'working' },
        },
        {
          id: 'c3',
          name: 'Writer',
          target: { kind: 'tool', tool: 'codex', model: 'x-1', token_file: null },
        },
      ],
    });
    expect(text()).toContain('OpenAI-compatible endpoint: https://example.com/v1');
    expect(text()).toContain('Claude, different account');
    expect(text()).toContain('Codex, model x-1');
    expect(card(app, 'Work server').getByText('Default')).toBeTruthy();
    expect(card(app, 'Work server').getByText('Not tested')).toBeTruthy();
    expect(card(app, 'Home account').getByText('Working')).toBeTruthy();
  });
});

describe('a connection reads as one thing', () => {
  const tool = (id: string, name: string, more: object = {}) => ({
    id,
    name,
    target: {
      kind: 'tool' as const,
      tool: 'codex' as const,
      model: null,
      token_file: null,
      ...more,
    },
  });
  const line = (app: Page, name: string) =>
    app.pane.getByRole('group', { name }).querySelector('.ch .sub:not([aria-live] *)')
      ?.textContent ?? null;

  it('does not say the tool twice, and says how it did above the buttons', async () => {
    const app = await withAi({
      connections: [
        tool('c1', 'Codex'),
        tool('c2', 'Codex 2', { model: 'x-1' }),
        {
          id: 'c3',
          name: 'My claude',
          target: { kind: 'tool', tool: 'claude', model: null, token_file: '~/token' },
        },
        tool('c4', 'Writer'),
      ],
    });
    expect(line(app, 'Codex')).toBeNull();
    expect(line(app, 'Codex 2')).toBe('Model x-1');
    expect(line(app, 'My claude')).toBe('Different account');
    expect(line(app, 'Writer')).toBe('Codex');
    const entry = app.pane.getByRole('group', { name: 'Writer' });
    const status = entry.querySelector('[aria-live]')!;
    const test = within(entry).getByRole('button', { name: 'Test Writer' });
    expect(status.compareDocumentPosition(test) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe('tools found on the engine', () => {
  const found = [
    { tool: 'claude' as const, signedIn: true },
    { tool: 'codex' as const, signedIn: false },
    { tool: 'command_code' as const, signedIn: null },
  ];

  it('says it is looking without holding up the page', async () => {
    const app = await ai({ ai: { found } });
    app.pane.getByRole('button', { name: 'Done' }).click();
    const release = app.engine.hold('ai_found');
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'Appearance' }));
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'AI' }));
    const pane = within(dialog('Settings'));
    await pane.findByRole('heading', { name: 'Connections' });
    release();
  });

  it('offers the ones with no connection, and adds and tests one', async () => {
    const app = await withAi({
      found,
      connections: [
        { ...LAPTOP, id: 'c1', target: { ...LAPTOP.target, token_file: '~/token' }, name: 'Other' },
      ],
    });
    await app.pane.findByRole('heading', { name: 'Found on this Mac' });
    expect(text()).toContain('Signed in');
    expect(text()).toContain('Not signed in');
    await app.user.click(app.pane.getByRole('button', { name: 'Add Claude' }));
    expect(sent(app, 'ai_connection_save')).toEqual([
      {
        draft: {
          id: null,
          name: 'Claude',
          target: { kind: 'tool', tool: 'claude', model: null, token_file: null },
          key: null,
        },
      },
    ]);
    await waitFor(() => expect(sent(app, 'ai_connection_test')).toEqual([{ id: 'c2' }]));
    expect(app.pane.queryByRole('button', { name: 'Add Claude' })).toBeNull();
    expect(app.pane.getByRole('button', { name: 'Add Codex' })).toBeTruthy();
    const testing = card(app, 'Claude').getByRole('button', { name: /^Testing / });
    await waitFor(() => expect(focused()).toBe(testing));
    app.engine.tested('c2');
    await waitFor(() => expect(card(app, 'Claude').getByText('Working')).toBeTruthy());
  });

  it('shows the looking line while the tools are being looked for', async () => {
    const app = await renderApp({ ai: { found } });
    const release = app.engine.hold('ai_found');
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'AI' }));
    const pane = within(dialog('Settings'));
    expect(await pane.findByText('Looking for AI tools')).toBeTruthy();
    expect(pane.getByRole('button', { name: 'Add connection' })).toBeTruthy();
    release();
    await pane.findByRole('button', { name: 'Add Claude' });
    expect(pane.queryByText('Looking for AI tools')).toBeNull();
  });

  it('names the Mac on a companion', async () => {
    await withAi({ found }, { device: PHONE });
    await waitFor(() => expect(text()).toContain('Found on Sam’s MacBook'));
    expect(text()).toContain('can run commands on Sam’s MacBook as you.');
  });

  it('offers no local commands on an engine that cannot run them', async () => {
    const app = await withAi({ tools: false, found });
    await openForm(app);
    expect(app.pane.queryByRole('radiogroup', { name: 'Kind' })).toBeNull();
    expect(field(app, 'Endpoint address')).toBeTruthy();
    expect(text()).not.toContain('run commands');
    expect(sent(app, 'ai_found')).toEqual([]);
  });
});

describe('adding a connection', () => {
  it('keeps the models offered in sight of the field, and says when there are more', async () => {
    const shown = vi.spyOn(Element.prototype, 'scrollIntoView');
    const app = await withAi({ models: Array.from({ length: 10 }, (_, n) => `model-${n}`) });
    await openForm(app);
    await app.user.type(field(app, 'Endpoint address'), 'https://example.com/v1');
    await app.user.tab();
    const offers = await app.pane.findByRole('group', { name: 'Models this endpoint offers' });
    expect(offers.querySelectorAll('button')).toHaveLength(8);
    expect(offers.textContent).toContain('Type to find 2 more');
    shown.mockClear();
    await app.user.click(field(app, 'Model'));
    await waitFor(() => expect(shown.mock.contexts).toContain(offers));
    shown.mockRestore();
  });

  it('moves on with Enter on a phone and sends the form only from the last field', async () => {
    const app = await ai({ device: PHONE }, 390);
    await openForm(app);
    await app.user.type(field(app, 'Name'), 'Work server{Enter}');
    expect(focused()).toBe(field(app, 'Endpoint address'));
    await app.user.keyboard('https://example.com/v1{Enter}');
    expect(focused()).toBe(field(app, 'API key'));
    await app.user.keyboard('{Enter}');
    expect(focused()).toBe(field(app, 'Model'));
    expect(sent(app, 'ai_connection_save')).toEqual([]);
    await app.user.keyboard('small{Enter}');
    await waitFor(() => expect(sent(app, 'ai_connection_save')).toHaveLength(1));
  });

  it('adds an endpoint, tests it and forgets the key', async () => {
    const app = await withAi({ models: ['small', 'large'] });
    await openForm(app);
    expect(focused()).toBe(field(app, 'Name'));
    await app.user.type(field(app, 'Name'), 'Work server');
    const address = field(app, 'Endpoint address');
    expect(address.placeholder).toBe('https://example.com/v1');
    expect(address.getAttribute('inputmode')).toBe('url');
    await app.user.type(address, 'https://example.com/v1');
    expect(field(app, 'API key').type).toBe('password');
    await app.user.type(field(app, 'API key'), 'invented-key');
    await app.user.tab();
    await waitFor(() =>
      expect(sent(app, 'ai_models').at(-1)).toEqual({
        address: 'https://example.com/v1',
        key: 'invented-key',
        id: null,
      }),
    );
    const offers = () =>
      app.pane
        .queryAllByRole('group', { name: 'Models this endpoint offers' })
        .flatMap((g) => [...g.querySelectorAll('button')].map((b) => b.textContent));
    await waitFor(() => expect(offers()).toEqual(['small', 'large']));
    await app.user.type(field(app, 'Model'), 'la');
    expect(offers()).toEqual(['large']);
    await app.user.click(app.pane.getByRole('button', { name: 'large' }));
    expect(field(app, 'Model').value).toBe('large');
    expect(focused()).toBe(field(app, 'Model'));
    expect(offers()).toEqual([]);
    await app.user.clear(field(app, 'Model'));
    await app.user.type(field(app, 'Model'), 'large{Enter}');
    await waitFor(() => expect(sent(app, 'ai_connection_test')).toEqual([{ id: 'c1' }]));
    expect(sent(app, 'ai_connection_save')).toEqual([
      {
        draft: {
          id: null,
          name: 'Work server',
          target: { kind: 'endpoint', address: 'https://example.com/v1', model: 'large' },
          key: 'invented-key',
        },
      },
    ]);
    expect(app.pane.queryByLabelText('API key')).toBeNull();
    await waitFor(() =>
      expect(focused()).toBe(card(app, 'Work server').getByRole('button', { name: /^Testing / })),
    );
    await openForm(app);
    expect(field(app, 'API key').value).toBe('');
  });

  it('says what is missing and goes there, keeping what was typed', async () => {
    const app = await ai();
    await openForm(app);
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    expect(text()).toContain('Give this connection a name.');
    expect(focused()).toBe(field(app, 'Name'));
    await app.user.type(field(app, 'Name'), 'Mine');
    await app.user.type(field(app, 'Endpoint address'), 'nope');
    await app.user.type(field(app, 'Model'), 'small');
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    expect(focused()).toBe(field(app, 'Endpoint address'));
    expect(field(app, 'Endpoint address').getAttribute('aria-invalid')).toBe('true');
    expect(sent(app, 'ai_connection_save')).toEqual([]);

    await app.user.clear(field(app, 'Endpoint address'));
    await app.user.type(field(app, 'Endpoint address'), 'https://example.com/v1');
    app.engine.refuse('ai_connection_save', 'That model name is not allowed.');
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await waitFor(() => expect(focused()).toBe(field(app, 'Model')));
    expect(text()).toContain('That model name is not allowed.');
    expect(field(app, 'Name').value).toBe('Mine');
    expect(field(app, 'Model').value).toBe('small');
  });

  it('asks only Claude for a different account', async () => {
    const app = await ai();
    await openForm(app);
    await app.user.click(app.pane.getByRole('radio', { name: 'Local command' }));
    expect(field(app, 'Name').value).toBe('Claude');
    expect(field(app, 'Model').placeholder).toBe('The tool’s own choice');
    const account = () => app.pane.queryByRole('checkbox', { name: 'Use a different account' });
    expect(account()).not.toBeNull();
    expect(app.pane.queryByLabelText('Token file')).toBeNull();
    await app.user.click(app.pane.getByRole('radio', { name: 'Codex' }));
    expect(account()).toBeNull();
    expect(field(app, 'Name').value).toBe('Codex');
    await app.user.click(app.pane.getByRole('radio', { name: 'Claude' }));
    await app.user.click(account()!);
    expect(field(app, 'Token file').placeholder).toBe('~/.config/claude/token');
    expect(text()).toContain('Talaria keeps only where the file is, never what is in it.');
    await app.user.type(field(app, 'Token file'), '~/token');
    await app.user.click(account()!);
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await waitFor(() =>
      expect(sent(app, 'ai_connection_save')).toEqual([
        {
          draft: {
            id: null,
            name: 'Claude',
            target: { kind: 'tool', tool: 'claude', model: null, token_file: null },
            key: null,
          },
        },
      ]),
    );
  });

  it('sends the token file for a different account', async () => {
    const app = await ai();
    await openForm(app);
    await app.user.click(app.pane.getByRole('radio', { name: 'Local command' }));
    await app.user.clear(field(app, 'Name'));
    await app.user.type(field(app, 'Name'), 'Second');
    await app.user.click(app.pane.getByRole('checkbox', { name: 'Use a different account' }));
    await app.user.type(field(app, 'Token file'), '~/token{Enter}');
    await waitFor(() =>
      expect(sent(app, 'ai_connection_save')[0]).toMatchObject({
        draft: { name: 'Second', target: { token_file: '~/token' } },
      }),
    );
  });

  it('closes on Cancel and gives focus back', async () => {
    const app = await ai();
    await openForm(app);
    await app.user.click(app.pane.getByRole('button', { name: 'Cancel' }));
    await waitFor(() =>
      expect(focused()).toBe(app.pane.getByRole('button', { name: 'Add connection' })),
    );
  });

  it('keeps what was typed, but not the key, across closing Settings', async () => {
    const app = await ai();
    await openForm(app);
    await app.user.type(field(app, 'Name'), 'Mine');
    await app.user.type(field(app, 'API key'), 'invented-key');
    await app.user.click(app.pane.getByRole('button', { name: 'Done' }));
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    await app.user.click(within(dialog('Settings')).getByRole('button', { name: 'AI' }));
    const pane = within(dialog('Settings'));
    expect(((await pane.findByLabelText('Name')) as HTMLInputElement).value).toBe('Mine');
    expect((pane.getByLabelText('API key') as HTMLInputElement).value).toBe('');
  });
});

describe('the form', () => {
  const local = async (app: Page) => {
    await openForm(app);
    await app.user.click(app.pane.getByRole('radio', { name: 'Local command' }));
  };
  const asked = () => dialog('Discard what you typed?');

  it('suggests a name that is not taken', async () => {
    const app = await withAi({ connections: [{ ...LAPTOP, id: 'c1', name: 'claude' }] });
    await local(app);
    expect(field(app, 'Name').value).toBe('Claude 2');
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await waitFor(() =>
      expect(sent(app, 'ai_connection_save')[0]).toMatchObject({ draft: { name: 'Claude 2' } }),
    );
  });

  it('asks before another form replaces one partly filled', async () => {
    const app = await withAi({ connections: [WORK] });
    await openForm(app);
    await app.user.type(field(app, 'Name'), 'Mine');
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    await app.user.click(within(asked()).getByRole('button', { name: 'Cancel' }));
    expect(field(app, 'Name').value).toBe('Mine');
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    await app.user.click(within(asked()).getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(focused()).toBe(field(app, 'Name')));
    expect(field(app, 'Name').value).toBe('Work server');

    await app.user.type(field(app, 'Model'), '-2');
    await openForm(app);
    await app.user.click(within(asked()).getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(field(app, 'Name').value).toBe(''));
  });

  it('does not ask when nothing was typed', async () => {
    const app = await withAi({ connections: [WORK] });
    await openForm(app);
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    expect(screen.queryByRole('dialog', { name: 'Discard what you typed?' })).toBeNull();
    expect(field(app, 'Name').value).toBe('Work server');
  });

  it('is not closed by the save of one that was left', async () => {
    const app = await withAi({ connections: [WORK] });
    await local(app);
    const release = app.engine.hold('ai_connection_save');
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await app.user.click(app.pane.getByRole('button', { name: 'Cancel' }));
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    await app.user.type(field(app, 'Model'), '-2');
    release();
    await waitFor(() => expect(sent(app, 'ai_connection_test')).toHaveLength(1));
    expect(field(app, 'Model').value).toBe('small-2');
    expect(focused()).toBe(field(app, 'Model'));
    expect(
      app.pane.getByRole('button', { name: 'Save and test' }).hasAttribute('aria-disabled'),
    ).toBe(false);
  });

  it('drops the call for the key once the address is put back', async () => {
    const app = await withAi({ connections: [WORK] });
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    await app.user.type(field(app, 'Endpoint address'), '2');
    await app.user.click(app.pane.getByRole('button', { name: 'Save and test' }));
    expect(text()).toContain('Enter the key again for the new address.');
    await app.user.type(field(app, 'Endpoint address'), '{Backspace}');
    expect(text()).not.toContain('Enter the key again');
  });

  it('brings the label into view with the field that needs work', async () => {
    const app = await ai();
    await openForm(app);
    const shown = vi.spyOn(Element.prototype, 'scrollIntoView');
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await waitFor(() => expect(shown).toHaveBeenCalled());
    expect(shown.mock.contexts.at(-1)).toBe(field(app, 'Name').parentElement);
    shown.mockRestore();
  });

  it.each([
    [
      'Take the user name and password out of the address. Put a key in the API key field.',
      'Endpoint address',
    ],
    [
      'Use https. Plain http is only for this device, your network or Tailscale.',
      'Endpoint address',
    ],
    ['Enter the API key again, because the address changed.', 'API key'],
    ['That key has characters a key cannot have. Copy it again.', 'API key'],
    ['A model name cannot start with -. Change the model.', 'Model'],
    ['Another connection has that name. Enter a different one.', 'Name'],
  ])('puts "%s" beside %s', async (refusal, beside) => {
    const app = await ai();
    await openForm(app);
    await app.user.type(field(app, 'Name'), 'Mine');
    await app.user.type(field(app, 'Endpoint address'), 'https://example.com/v1');
    await app.user.type(field(app, 'Model'), 'small');
    app.engine.refuse('ai_connection_save', refusal);
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await waitFor(() => expect(focused()).toBe(field(app, beside)));
  });

  it('puts a refused token file beside it', async () => {
    const app = await ai();
    await local(app);
    await app.user.click(app.pane.getByRole('checkbox', { name: 'Use a different account' }));
    await app.user.type(field(app, 'Token file'), '~/model');
    app.engine.refuse(
      'ai_connection_save',
      '~/model is not a file. Choose the file that holds the token.',
    );
    await app.user.click(app.pane.getByRole('button', { name: 'Add and test' }));
    await waitFor(() => expect(focused()).toBe(field(app, 'Token file')));
  });
});

describe('another engine', () => {
  it('is not filled by answers still on their way from the last one', async () => {
    const engine = fakeEngine({
      ai: { connections: [WORK], found: [{ tool: 'codex', signedIn: true }] },
    });
    const app = new App(createClient(engine.transport), []);
    const releases = [engine.hold('ai_view'), engine.hold('ai_found')];
    const answers = [app.ai.load(), app.ai.look()];
    app.ai.reset();
    for (const release of releases) release();
    await Promise.all(answers);
    expect(app.ai.view).toBeNull();
    expect(app.ai.found).toBeNull();
    expect(app.ai.looking).toBe(false);
  });
});

describe('editing a connection', () => {
  const edit = async (app: Page) => {
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
  };

  it('keeps the saved key without it being typed again', async () => {
    const app = await withAi({ connections: [WORK] });
    await edit(app);
    expect(field(app, 'Name').value).toBe('Work server');
    expect(focused()).toBe(field(app, 'Name'));
    expect(field(app, 'API key').placeholder).toBe('A key is saved');
    await app.user.clear(field(app, 'Model'));
    await app.user.type(field(app, 'Model'), 'large');
    await app.user.click(app.pane.getByRole('button', { name: 'Save and test' }));
    await waitFor(() => expect(sent(app, 'ai_connection_test')).toEqual([{ id: 'c1' }]));
    expect(sent(app, 'ai_connection_save')[0]).toMatchObject({ draft: { id: 'c1', key: null } });
    await waitFor(() =>
      expect(focused()).toBe(app.pane.getByRole('button', { name: 'Edit Work server' })),
    );
  });

  it('asks for the key again when the address changes', async () => {
    const app = await withAi({ connections: [WORK] });
    await edit(app);
    await app.user.type(field(app, 'Endpoint address'), '/new');
    expect(text()).toContain('The address changed. Enter the key again, or remove it.');
    await app.user.click(app.pane.getByRole('button', { name: 'Save and test' }));
    expect(focused()).toBe(field(app, 'API key'));
    expect(sent(app, 'ai_connection_save')).toEqual([]);
    await app.user.type(field(app, 'API key'), 'invented-key{Enter}');
    await waitFor(() =>
      expect(sent(app, 'ai_connection_save')[0]).toMatchObject({
        draft: { key: 'invented-key' },
      }),
    );
  });

  it('can remove the saved key', async () => {
    const app = await withAi({ connections: [WORK] });
    await edit(app);
    await app.user.click(app.pane.getByRole('checkbox', { name: 'Remove the saved key' }));
    await app.user.click(app.pane.getByRole('button', { name: 'Save and test' }));
    await waitFor(() =>
      expect(sent(app, 'ai_connection_save')[0]).toMatchObject({ draft: { key: '' } }),
    );
  });

  it('gives focus back on Cancel', async () => {
    const app = await withAi({ connections: [WORK] });
    await edit(app);
    await app.user.click(app.pane.getByRole('button', { name: 'Cancel' }));
    await waitFor(() =>
      expect(focused()).toBe(app.pane.getByRole('button', { name: 'Edit Work server' })),
    );
  });
});

describe('testing, default and removing', () => {
  it('says why a test failed and offers to retry', async () => {
    const app = await withAi({ connections: [WORK] });
    const work = card(app, 'Work server');
    await app.user.click(work.getByRole('button', { name: /^Test / }));
    expect(work.getByText('Testing the connection')).toBeTruthy();
    expect(work.getByRole('button', { name: /^Testing / }).getAttribute('aria-disabled')).toBe(
      'true',
    );
    await app.user.click(work.getByRole('button', { name: /^Testing / }));
    expect(sent(app, 'ai_connection_test')).toHaveLength(1);
    app.engine.tested('c1', 'The key was refused. Check it and retry.');
    await waitFor(() => expect(work.getByText(/The key was refused/)).toBeTruthy());
    expect(work.getByText(/The key was refused/).closest('[aria-live="polite"]')).toBeTruthy();
    await app.user.click(work.getByRole('button', { name: 'Retry Work server' }));
    expect(sent(app, 'ai_connection_test')).toHaveLength(2);
  });

  it('changes the default, and Undo sets the previous one back', async () => {
    const app = await withAi({ connections: [WORK, LAPTOP] });
    await app.user.click(card(app, 'Claude').getByRole('button', { name: 'Make default: Claude' }));
    await waitFor(() => expect(card(app, 'Claude').getByText('Default')).toBeTruthy());
    expect(screen.getByText('Claude is now the default.')).toBeTruthy();
    await waitFor(() =>
      expect(focused()).toBe(card(app, 'Claude').getByRole('button', { name: /^Test / })),
    );
    await app.user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(card(app, 'Work server').getByText('Default')).toBeTruthy());
    await waitFor(() =>
      expect(focused()).toBe(card(app, 'Claude').getByRole('button', { name: /^Test / })),
    );
    expect(sent(app, 'ai_default_set')).toEqual([{ id: 'c2' }, { id: 'c1' }]);
  });

  it('removes from the edit form, asking first and saying what will happen', async () => {
    const app = await withAi({ connections: [WORK, LAPTOP] });
    const remove = () => app.pane.getByRole('button', { name: 'Remove Work server' });
    expect(app.pane.queryByRole('button', { name: /^Remove/ })).toBeNull();
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    await app.user.click(remove());
    const asked = () => dialog('Remove Work server?');
    expect(asked().textContent).toContain('Modules using it go back to the default.');
    expect(asked().textContent).toContain('Claude becomes the default.');
    await app.user.click(within(asked()).getByRole('button', { name: 'Cancel' }));
    expect(sent(app, 'ai_connection_remove')).toEqual([]);
    await waitFor(() => expect(focused()).toBe(remove()));
    await app.user.click(remove());
    await app.user.click(within(asked()).getByRole('button', { name: 'Remove' }));
    await waitFor(() => expect(app.pane.queryByText('Work server')).toBeNull());
    expect(app.pane.queryByLabelText('API key')).toBeNull();
    expect(screen.getByText('Work server removed. Claude is now the default.')).toBeTruthy();
    await waitFor(() =>
      expect(focused()).toBe(card(app, 'Claude').getByRole('button', { name: /^Test / })),
    );
  });

  it('goes to Add connection after the last one is removed', async () => {
    const app = await withAi({ connections: [WORK] });
    await app.user.click(app.pane.getByRole('button', { name: 'Edit Work server' }));
    await app.user.click(app.pane.getByRole('button', { name: 'Remove Work server' }));
    await app.user.click(
      within(dialog('Remove Work server?')).getByRole('button', { name: 'Remove' }),
    );
    await waitFor(() =>
      expect(focused()).toBe(app.pane.getByRole('button', { name: 'Add connection' })),
    );
  });

  it('offers no removing while adding', async () => {
    const app = await ai();
    await openForm(app);
    expect(app.pane.queryByRole('button', { name: /^Remove/ })).toBeNull();
  });
});

describe('AI for each module', () => {
  const select = (app: Page, name: string) =>
    app.pane.getByRole('combobox', { name: `AI for ${name}` }) as HTMLSelectElement;

  it('chooses the default, a connection or nothing', async () => {
    const app = await withAi({ connections: [WORK, LAPTOP] });
    const mail = select(app, 'Mail');
    expect([...mail.options].map((o) => o.textContent)).toEqual([
      'Default (Work server)',
      'Work server',
      'Claude',
      'Off',
    ]);
    await app.user.selectOptions(mail, 'Claude');
    await app.user.selectOptions(mail, 'Off');
    await app.user.selectOptions(mail, 'Default (Work server)');
    await waitFor(() =>
      expect(sent(app, 'ai_module_set')).toEqual([
        { module: 'mail', choice: { use: 'connection', id: 'c2' } },
        { module: 'mail', choice: { use: 'off' } },
        { module: 'mail', choice: { use: 'default' } },
      ]),
    );
  });

  it('says which module is off, and is not there with no modules', async () => {
    const app = await withAi({}, { needsAi: true });
    expect(text()).toContain('Module is off');
    await app.user.click(app.pane.getByRole('button', { name: 'Done' }));
  });

  it('is hidden with no modules', async () => {
    const app = await ai({ modules: [] });
    expect(app.pane.queryByRole('heading', { name: 'AI for each module' })).toBeNull();
  });
});

describe('a module that needs AI', () => {
  it('leads from its page to the AI page', async () => {
    const app = await renderApp({ needsAi: true });
    await app.user.click(screen.getByRole('button', { name: 'Settings' }));
    const settings = within(dialog('Settings'));
    await app.user.click(settings.getByRole('button', { name: 'Mail Off' }));
    await app.user.click(settings.getByRole('button', { name: /Set up AI/ }));
    await waitFor(() =>
      expect(focused()).toBe(settings.getByRole('button', { name: 'Add connection' })),
    );
  });
});

describe('offline', () => {
  it('can be read but not changed', async () => {
    const app = await withAi({ connections: [WORK, LAPTOP] }, { device: PHONE });
    app.engine.stop();
    await waitFor(() => expect(text()).toContain('Changes are off until your Mac answers.'));
    expect(text()).toContain('https://example.com/v1');
    for (const name of ['Edit Work server', 'Add connection'])
      expect(app.pane.getByRole('button', { name }).hasAttribute('disabled')).toBe(true);
    expect(
      card(app, 'Claude').getByRole('button', { name: 'Make default: Claude' }),
    ).toHaveProperty('disabled', true);
    expect(app.pane.getByRole('combobox', { name: 'AI for Mail' })).toHaveProperty(
      'disabled',
      true,
    );
  });
});

const totals = (patch: Partial<AiUsageView['total']> = {}): AiUsageView['total'] => ({
  requests: 3,
  failed: 1,
  tokensIn: 12_400,
  tokensOut: 800,
  fresh: 2_400,
  cacheRead: 9_000,
  cacheWritten: 1_000,
  thinking: 300,
  usd: 4.2,
  usdWorkedOut: 1.44,
  noCost: 2,
  priced: 1,
  ...patch,
});
const usage = (
  patch: Partial<AiUsageView['total']> = {},
  more: Partial<AiUsageView> = {},
): AiUsageView => ({
  total: totals(patch),
  rows: [
    {
      module: 'mail',
      name: 'Mail',
      purpose: 'reply',
      label: 'Replies',
      total: totals(patch),
      medianSeconds: 4.2,
    },
  ],
  models: [],
  connections: [],
  days: [],
  unpriced: [],
  ...more,
});
const request = (id: number, patch: Partial<AiRequestRow> = {}): AiRequestRow => ({
  id,
  at: '2026-12-26T09:05',
  name: 'Mail',
  label: 'Replies',
  connection: 'Work server',
  model: 'small',
  outcome: 'done',
  tokensIn: 115,
  tokensOut: 3,
  usd: 0.004,
  workedOut: false,
  seconds: 2,
  fate: null,
  edited: null,
  ...patch,
});
const spoken = (element: Element | null) => element?.textContent?.replace(/\s+/g, ' ') ?? '';

describe('what AI has been used for', () => {
  async function inUsage(options: FakeOptions = {}, width = 1440) {
    const app = await ai(options, width);
    await app.user.click(app.pane.getByRole('button', { name: /^Usage, / }));
    return app;
  }
  const used = (more: FakeAi = {}, width = 1440) =>
    inUsage(
      {
        ai: {
          usage: {
            month: usage(),
            all: usage({ requests: 9, usd: null, usdWorkedOut: 0, noCost: 9 }),
          },
          requests: [
            request(3, { outcome: 'usage_limit', usd: null, tokensIn: null, tokensOut: null }),
            request(2, { at: '2026-12-22T18:00' }),
            request(1, { name: 'Talaria', label: 'Connection tests', model: null }),
          ],
          ...more,
        },
      },
      width,
    );
  const group = (app: Page, name: string) =>
    spoken(app.pane.getByRole('heading', { level: 3, name }).parentElement);

  const total = (app: Page) => spoken(app.pane.getByRole('group', { name: 'Total' }));

  it('leads with the total, and says what of it is Talaria’s working, unknown or failed', async () => {
    const app = await used();
    await waitFor(() => expect(total(app)).toContain('$4.20'));
    expect(total(app)).toContain('12.4K tokens in, 800 out, in 3 requests');
    expect(total(app)).toContain(
      '$1.44 worked out by Talaria · 2 requests with no known cost · 1 failed',
    );
    expect(group(app, 'Usage')).toContain('At the services’ prices per token, plan or not.');
    expect(group(app, 'Usage')).not.toContain('no known price');
  });

  it('leaves out of the quiet line what does not apply, and names models with no price', async () => {
    const app = await used({
      usage: {
        month: usage(
          { usdWorkedOut: 0, noCost: 0, failed: 0, requests: 1 },
          { unpriced: ['tiny-model', 'other-model'] },
        ),
      },
    });
    await waitFor(() => expect(total(app)).toContain('in 1 request'));
    expect(total(app)).not.toMatch(/worked out|no known cost|failed/);
    expect(group(app, 'Usage')).toContain(
      'No known price for some requests to tiny-model, other-model: only their tokens count.',
    );
  });

  it('starts the quiet line with a capital', async () => {
    const app = await used({ usage: { month: usage({ usdWorkedOut: 0.004 }) } });
    await waitFor(() => expect(total(app)).toContain('Under $0.01 worked out by Talaria'));
  });

  it('changes to all time by keyboard, and never shows an unknown cost as zero', async () => {
    const app = await used();
    const month = app.pane.getByRole('radio', { name: 'This month' });
    await waitFor(() => expect(total(app)).toContain('$4.20'));
    month.focus();
    await app.user.keyboard('{ArrowRight}');
    await waitFor(() => expect(total(app)).toContain('in 9 requests'));
    expect(app.pane.getByRole('radio', { name: 'All time' }).getAttribute('aria-checked')).toBe(
      'true',
    );
    expect(total(app)).toContain('Cost not known');
    expect(total(app)).not.toContain('$');
  });

  it('says after a request’s cost when Talaria worked it out', async () => {
    const app = await used({ requests: [request(1, { usd: 0.12, workedOut: true })] });
    await waitFor(() =>
      expect(group(app, 'Recent requests')).toContain('3 out, $0.12 worked out, 2 s.'),
    );
  });

  const day = (date: string, module: 'mail' | 'apply', usd: number | null, tokens = 1000) => ({
    date,
    module,
    name: module === 'mail' ? 'Mail' : 'Auto Apply',
    total: totals({
      requests: 1,
      usd,
      noCost: usd === null ? 1 : 0,
      tokensIn: tokens,
      tokensOut: 0,
    }),
  });
  const DAYS = [
    day('2026-12-03', 'mail', 0.3, 2000),
    day('2026-12-03', 'apply', 0.2, 500),
    day('2026-12-05', 'apply', null, 700),
  ];
  const charted = () => used({ usage: { month: usage({}, { days: DAYS }) } });
  const bars = (app: Page, name: string) => within(app.pane.getByRole('group', { name }));

  it('draws a column a day by module, and says each one in words', async () => {
    const app = await charted();
    await app.pane.findByRole('group', { name: 'Cost by day and module' });
    const chart = bars(app, 'Cost by day and module');
    expect(chart.getAllByRole('button')).toHaveLength(26);
    expect(chart.getByRole('button', { name: 'Tuesday 1 December, no requests' })).toBeTruthy();
    expect(
      chart.getByRole('button', {
        name: 'Thursday 3 December, $0.50: Mail $0.30, Auto Apply $0.20',
      }),
    ).toBeTruthy();
    expect(chart.getByRole('button', { name: 'Saturday 5 December, cost not known' })).toBeTruthy();
    expect(spoken(app.pane.getByRole('list', { name: 'Modules' }))).toMatch(/Mail.*Auto Apply/);
    expect(text()).toContain('December · Most in a day: $0.50, on 3 December');
    // A day of use with no known cost still shows that there was use.
    expect(
      chart.getByRole('button', { name: /^Saturday 5 December/ }).querySelector('.stack.stub'),
    ).not.toBeNull();
    expect(
      chart.getByRole('button', { name: /^Tuesday 1 December/ }).querySelector('.stack'),
    ).toBeNull();
  });

  it('gives each module its own series colour by its place, whichever are drawn', async () => {
    const own = { ...day('2026-12-04', 'mail', 0.1), module: null, name: 'Talaria' };
    const swatches = async (days: AiUsageView['days']) => {
      const app = await inUsage({
        modules: ['mail', 'apply', 'money'],
        ai: { usage: { month: usage({}, { days }) } },
      });
      const legend = await app.pane.findByRole('list', { name: 'Modules' });
      return within(legend)
        .getAllByRole('listitem')
        .map((li) => `${spoken(li).trim()} ${li.querySelector('i')!.style.background}`);
    };
    expect(await swatches([own, ...DAYS])).toEqual([
      'Mail var(--use-1)',
      'Auto Apply var(--use-2)',
      'Talaria var(--use-own)',
    ]);
    cleanup();
    expect(await swatches([day('2026-12-03', 'apply', 0.2)])).toEqual(['Auto Apply var(--use-2)']);
  });

  it('switches to tokens, and is read with one tab stop and the arrows', async () => {
    const app = await charted();
    await app.user.click(await app.pane.findByRole('radio', { name: 'Tokens' }));
    const chart = bars(app, 'Tokens by day and module');
    const third = chart.getByRole('button', {
      name: 'Thursday 3 December, 2,500 tokens: Mail 2,000, Auto Apply 500',
    });
    const stops = chart.getAllByRole('button').filter((b) => b.tabIndex === 0);
    expect(stops).toEqual([chart.getByRole('button', { name: /^Saturday 5 December/ })]);
    third.focus();
    await app.user.keyboard('{ArrowRight}');
    expect(focused()).toBe(chart.getByRole('button', { name: 'Friday 4 December, no requests' }));
    await app.user.keyboard('{End}');
    expect(focused()).toBe(chart.getByRole('button', { name: /^Saturday 26 December/ }));
    await app.user.keyboard('{Home}');
    expect(focused()).toBe(chart.getByRole('button', { name: /^Tuesday 1 December/ }));
  });

  const use = (
    purpose: string,
    label: string,
    patch: Partial<AiUsageView['total']>,
    medianSeconds: number | null = null,
  ) => ({ module: 'mail', name: 'Mail', purpose, label, total: totals(patch), medianSeconds });
  const broken = () =>
    used({
      usage: {
        month: usage(
          { usd: 4 },
          {
            rows: [
              use('a', 'Unpriced, few', { usd: null, tokensIn: 10, tokensOut: 1 }),
              use('b', 'Cheap', { usd: 1 }),
              use('c', 'Unpriced, many', { usd: null, tokensIn: 90_000, tokensOut: 1 }),
              use(
                'd',
                'Dear',
                {
                  requests: 5,
                  noCost: 1,
                  priced: 3,
                  failed: 0,
                  usd: 3,
                  fresh: 2_000,
                  cacheRead: null,
                  cacheWritten: 0,
                  tokensOut: 800,
                  thinking: 300,
                },
                125,
              ),
            ],
            models: [{ name: null, total: totals({ usd: 4 }) }],
            connections: [{ name: 'Work server', total: totals({ usd: 4 }) }],
          },
        ),
      },
    });
  const rows = (app: Page) =>
    [
      ...app.pane
        .getByRole('heading', { name: 'Breakdown' })
        .parentElement!.querySelectorAll('summary'),
    ].map(spoken);

  it('breaks the total down, dearest first and those of unknown cost by tokens after', async () => {
    const app = await broken();
    await app.pane.findByRole('heading', { name: 'Breakdown' });
    expect(rows(app).map((r) => r.match(/Mail: (Dear|Cheap|Unpriced, \w+)/)?.[1])).toEqual([
      'Dear',
      'Cheap',
      'Unpriced, many',
      'Unpriced, few',
    ]);
    expect(rows(app)[0]).toContain('$3.00');
    expect(rows(app)[0]).toContain('75% of the cost');
    expect(rows(app)[0]).toContain('12.4K tokens in, 800 out');
    expect(rows(app)[2]).toContain('Cost not known');
    expect(rows(app)[2]).not.toContain('%');
  });

  it('opens a row to the rest, saying what was not reported', async () => {
    const app = await broken();
    const row = (await app.pane.findByText('Mail: Dear')).closest('details')!;
    await app.user.click(row.querySelector('summary')!);
    expect(row.open).toBe(true);
    const said = [...row.querySelectorAll('dt')].map(
      (dt) => `${spoken(dt)}: ${spoken(dt.nextElementSibling)}`,
    );
    expect(said).toEqual([
      'Requests: 5',
      'New tokens: 2,000',
      'From cache: Not reported',
      'Written to cache: 0',
      'Written out: 800',
      'Of which thinking: 300',
      'Average cost per request: $1.00',
      'Typically takes: 2 min 5 s',
      'Failures: None',
    ]);
  });

  it('breaks down by model or connection, which have no time to say', async () => {
    const app = await broken();
    await app.user.click(await app.pane.findByRole('radio', { name: 'Model' }));
    expect(rows(app)).toEqual([expect.stringContaining('Model not named')]);
    await app.user.click(app.pane.getByRole('radio', { name: 'Connection' }));
    expect(rows(app)).toEqual([expect.stringContaining('Work server')]);
    expect(text()).not.toContain('Typically takes');
  });

  const COSTS = {
    month: { sent: 4, sentUsd: 3.2, unsent: 2, unsentUsd: 1.1 },
    all: { sent: 9, sentUsd: 9, unsent: 0, unsentUsd: 0 },
  };
  const applying = (more: FakeOptions = {}) =>
    inUsage({
      modules: ['apply'],
      ai: { usage: { month: usage(), all: usage() } },
      apply: { costs: COSTS },
      ...more,
    });
  const asked = (app: Page) =>
    sent(app, 'module_query')
      .map((p) => p as { name: string; input: unknown })
      .filter((p) => p.name === 'costs')
      .map((p) => p.input);
  const applications = (app: Page) => app.pane.queryByRole('group', { name: 'Applications' });

  const figures = (app: Page) =>
    [...applications(app)!.querySelectorAll('.set')].map(
      (row) => `${spoken(row.querySelector('.l')).trim()} = ${spoken(row.querySelector('.num'))}`,
    );

  it('says what applications cost, as Auto Apply has it, for the period shown', async () => {
    const app = await applying();
    await waitFor(() => expect(applications(app)).not.toBeNull());
    expect(figures(app)).toEqual(['Average for one sent4 sent = $0.80', 'On 2 not sent = $1.10']);
    expect(spoken(applications(app))).toContain(
      'Each counts in full, with what it cost in earlier months.',
    );
    expect(spoken(applications(app))).not.toContain('part of the total');
    expect(asked(app).at(-1)).toEqual({ period: 'month' });
    await app.user.click(app.pane.getByRole('radio', { name: 'All time' }));
    await waitFor(() => expect(figures(app)).toEqual(['Average for one sent9 sent = $1.00']));
    expect(spoken(applications(app))).toContain('This is part of the total above.');
    expect(asked(app).at(-1)).toEqual({ period: 'all' });
  });

  it('opens Auto Apply’s list, dearest first', async () => {
    const app = await applying();
    await waitFor(() => expect(applications(app)).not.toBeNull());
    await app.user.click(app.pane.getByRole('button', { name: 'Show them, dearest first' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull());
    await waitFor(() =>
      expect(
        sent(app, 'module_query').map((p) => p as { name: string; input: object }),
      ).toContainEqual(
        expect.objectContaining({
          name: 'list',
          input: { group: 'none', sort: { by: 'cost', down: true } },
        }),
      ),
    );
    expect(
      await screen.findByRole('button', { name: 'AI cost, sorted Highest first' }),
    ).toBeTruthy();
  });

  const headings = () => screen.getAllByRole('columnheader').map((h) => h.textContent?.trim());

  it('puts the cost beside the state, where it is in sight', async () => {
    const app = await applying();
    await waitFor(() => expect(applications(app)).not.toBeNull());
    await app.user.click(app.pane.getByRole('button', { name: 'Show them, dearest first' }));
    await screen.findByRole('button', { name: 'AI cost, sorted Highest first' });
    expect(headings().slice(0, 3)).toEqual(['Job', 'State', 'AI cost']);
  });

  it('shows each job’s cost on a phone’s cards, sorted by it', async () => {
    const app = await ai(
      {
        modules: ['apply'],
        device: PHONE,
        ai: { usage: { month: usage() } },
        apply: { costs: COSTS, jobs: [applyJob({ id: 'a', title: 'Spender', usd: 0.42 })] },
      },
      390,
    );
    await app.user.click(app.pane.getByRole('button', { name: /^Usage, / }));
    await waitFor(() => expect(applications(app)).not.toBeNull());
    await app.user.click(app.pane.getByRole('button', { name: 'Show them, dearest first' }));
    await waitFor(() =>
      expect(document.querySelector('.mrow .mfoot')?.textContent).toContain('AI cost $0.42'),
    );
  });

  it.each([
    ['Auto Apply is off', { off: true }],
    ['there is nothing to say', { apply: {} }],
  ])('leaves applications out when %s', async (_, options) => {
    const app = await applying(options);
    await waitFor(() => expect(total(app)).toContain('$4.20'));
    await new Promise((r) => setTimeout(r, 20));
    expect(applications(app)).toBeNull();
  });

  it('leaves applications out when they cannot be read', async () => {
    const app = await applying({ apply: { costs: null } });
    await waitFor(() => expect(asked(app).length).toBeGreaterThan(0));
    await new Promise((r) => setTimeout(r, 20));
    expect(applications(app)).toBeNull();
    expect(total(app)).toContain('$4.20');
  });

  it('names the months a chart spans, however far it has been slid', async () => {
    const app = await used({
      usage: { month: usage(), all: usage({}, { days: [day('2026-10-30', 'mail', 1)] }) },
    });
    await app.user.click(app.pane.getByRole('radio', { name: 'All time' }));
    await waitFor(() =>
      expect(text()).toContain('October to December · Most in a month: $1.00, in October'),
    );
  });

  it('says each share in sight, however small', async () => {
    const app = await used({
      usage: {
        month: usage(
          { usd: 1000 },
          { rows: [use('a', 'Big', { usd: 996 }), use('b', 'Small', { usd: 4 })] },
        ),
      },
    });
    await app.pane.findByRole('heading', { name: 'Breakdown' });
    expect(rows(app)[0]).toContain('100% of the cost');
    expect(rows(app)[1]).toContain('under 1% of the cost');
  });

  it('lists two connections that had the same name', async () => {
    const app = await used({
      usage: {
        month: usage(
          {},
          {
            connections: [
              { name: 'Work server', total: totals({ usd: 3 }) },
              { name: 'Work server', total: totals({ usd: 1 }) },
            ],
          },
        ),
      },
    });
    await app.user.click(await app.pane.findByRole('radio', { name: 'Connection' }));
    expect(rows(app)).toHaveLength(2);
  });

  it('lets a long button’s words wrap inside its card', () => {
    const css = readFileSync('src/lib/design/ai.css', 'utf8');
    const rule = /\.add > \.btn \{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(rule).toMatch(/white-space: normal/);
    expect(rule).toMatch(/max-width: 100%/);
  });

  it('lists the latest requests, with more on asking', async () => {
    const app = await used({}, 390);
    await waitFor(() => expect(group(app, 'Recent requests')).toContain('Usage limit reached'));
    expect(group(app, 'Recent requests')).toContain(
      'Today 09:05, Work server, small. Usage limit reached. Tokens and cost not reported.',
    );
    expect(group(app, 'Recent requests')).toContain(
      'Tue 22 Dec 18:00, Work server, small. Answered. 115 tokens in, 3 out, under $0.01, 2 s.',
    );
    expect(group(app, 'Recent requests')).not.toContain('Connection tests');
    await app.user.click(app.pane.getByRole('button', { name: 'Show more' }));
    await waitFor(() =>
      expect(group(app, 'Recent requests')).toContain('Talaria: Connection tests'),
    );
    expect(app.pane.queryByRole('button', { name: 'Show more' })).toBeNull();
  });

  it('says what became of an answer', async () => {
    const app = await used({
      requests: [
        request(3, { fate: 'used' }),
        request(2, { fate: 'edited', edited: 20 }),
        request(1, { fate: 'dropped' }),
      ],
    });
    await waitFor(() => expect(group(app, 'Recent requests')).toContain('Sent as written.'));
    expect(group(app, 'Recent requests')).toContain('Answered. Sent after changes. 115 tokens in');
    await app.user.click(app.pane.getByRole('button', { name: 'Show more' }));
    await waitFor(() => expect(group(app, 'Recent requests')).toContain('Not used.'));
  });

  it('says so when nothing has been asked', async () => {
    const app = await inUsage();
    await waitFor(() => expect(group(app, 'Usage')).toContain('No AI requests this month.'));
    expect(app.pane.queryByRole('heading', { name: 'Recent requests' })).toBeNull();
  });

  it('is found by searching settings', async () => {
    const app = await ai();
    await app.user.type(app.pane.getByRole('searchbox'), 'usage');
    expect(app.pane.getByRole('button', { name: /^Usage.*AI/ })).toBeTruthy();
  });
});
