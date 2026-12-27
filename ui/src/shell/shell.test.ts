import { screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { FakeOptions } from '../test/fake-engine';
import { dialog, mailRow, places, renderApp, settle } from '../test/render';

const names = () =>
  within(places())
    .getAllByRole('button')
    .map((b) => b.textContent?.trim().replace(/\d+$/, '').trim());

describe('production with no modules', () => {
  it('welcomes honestly, and shows only Home and Settings', async () => {
    await renderApp({ modules: [] });
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Saturday 26 December');
    expect(screen.getByText(/No modules are installed yet/)).toBeTruthy();
    expect(names()).toEqual(['Home']);
    expect(screen.getByRole('button', { name: 'Settings' })).toBeTruthy();
    expect(screen.queryByText('Sample data')).toBeNull();
    expect(screen.queryByRole('button', { name: 'New' })).toBeNull();
    expect(document.body.textContent).not.toMatch(/\bAI\b/);
  });

  it('lists no modules in Settings, and no module data', async () => {
    const { user } = await renderApp({ modules: [] });
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    expect(within(dialog('Settings')).queryByRole('heading', { name: 'Modules' })).toBeNull();
    // AI is set up in Settings before any module can use it.
    expect(within(dialog('Settings')).getByRole('button', { name: 'AI' })).toBeTruthy();
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Data' }));
    expect(
      within(dialog('Settings')).getByText(
        'No modules are installed yet, so there is no module data.',
      ),
    ).toBeTruthy();
  });

  it('has Home and More as its phone tabs, with the theme switch above Settings', async () => {
    const { user } = await renderApp({ modules: [] }, 390);
    expect(names()).toEqual(['Home', 'More']);
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    expect(
      within(dialog('More'))
        .getAllByRole('menuitem')
        .map((i) => i.textContent?.trim()),
    ).toEqual(['Dark mode', 'Settings']);
  });
});

describe('a phone with no engine', () => {
  const phone = {
    modules: [],
    device: { platform: 'android', role: 'none', canPair: false },
  } satisfies FakeOptions;

  it('explains what is missing without offering what does not work', async () => {
    const { engine } = await renderApp(phone, 390);
    expect(screen.getByRole('heading', { name: 'This phone has no engine' })).toBeTruthy();
    expect(screen.getByText(/runs on a Mac/)).toBeTruthy();
    expect(screen.getByText(/not available here/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /connect|set up/i })).toBeNull();
    expect(engine.calls.some((c) => c.method === 'home')).toBe(false);
  });

  it('keeps only the settings that make sense', async () => {
    const { user } = await renderApp(phone, 390);
    await user.click(within(places()).getByRole('button', { name: 'More' }));
    await user.click(screen.getByRole('menuitem', { name: 'Settings' }));
    const panes = within(dialog('Settings'));
    expect(panes.getByRole('button', { name: 'Appearance' })).toBeTruthy();
    expect(panes.getByRole('button', { name: 'General' })).toBeTruthy();
    expect(panes.getByRole('button', { name: 'Devices' })).toBeTruthy();
    for (const name of ['AI', 'Data', 'Mail', 'Transactions']) {
      expect(panes.queryByRole('button', { name })).toBeNull();
    }
  });
});

describe('modules', () => {
  it('leave and rejoin navigation as their switch changes', async () => {
    const { user } = await renderApp();
    expect(names()).toEqual(['Home', 'Mail', 'Transactions']);

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(within(dialog('Settings')).getByRole('button', { name: 'Mail' }));
    await user.click(screen.getByRole('switch', { name: 'Mail module' }));
    await user.click(screen.getByRole('button', { name: 'Done' }));
    await waitFor(() => expect(names()).toEqual(['Home', 'Transactions']));

    await settle();
    await user.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(names()).toEqual(['Home', 'Mail', 'Transactions']));
  });
});

describe('the command menu', () => {
  it('opens with /, narrows to what matches and runs it', async () => {
    const { user } = await renderApp();
    await user.keyboard('/trans');
    const menu = within(dialog('Command menu'));
    const first = () => menu.getAllByRole('option')[0]?.textContent;
    expect(first()).toContain('Transactions');
    expect(menu.queryByRole('option', { name: /Change theme/ })).toBeNull();

    await user.keyboard('{Enter}');
    await waitFor(() =>
      expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Transactions'),
    );
  });

  it('finds content by its subject and says when nothing matches', async () => {
    const { user } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'Search and commands' }));
    const input = screen.getByRole('combobox');
    await user.type(input, 'walk on sun');
    expect(within(dialog('Command menu')).getAllByRole('option')[0]?.textContent).toContain(
      'Walk on Sunday',
    );
    await user.clear(input);
    await user.type(input, 'zzqx');
    expect(screen.getByText('Nothing matches. Try fewer letters.')).toBeTruthy();
  });
});

describe('figures', () => {
  const figures = () => screen.getByRole('complementary', { name: 'Figures' });
  const headings = () =>
    within(figures())
      .getAllByRole('button', { name: /, show all$/ })
      .map((b) => b.textContent?.trim());

  it('are reordered and hidden, and the engine remembers', async () => {
    const { user, engine } = await renderApp();
    expect(headings()).toEqual(['Mail', 'Transactions']);

    await user.click(screen.getByRole('button', { name: 'Edit figures' }));
    await user.click(screen.getByRole('button', { name: 'Move Transactions up' }));
    expect(document.activeElement?.getAttribute('aria-label')).toBe('Move Transactions down');
    await user.click(screen.getByRole('switch', { name: 'Show Mail figures' }));
    await user.click(screen.getByRole('button', { name: 'Done editing figures' }));

    expect(headings()).toEqual(['Transactions']);
    expect(engine.settings.figuresOrder).toEqual(['money', 'mail']);
    expect(engine.settings.figuresHidden).toEqual(['mail']);
    expect(engine.calls.filter((c) => c.method === 'settings_set').length).toBeGreaterThan(1);
  });
});

describe('back', () => {
  it('closes the top layer, then goes Home, then lets the app be left', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(within(places()).getByRole('button', { name: 'Mail' }));
    await user.click(mailRow(/Lunch on Friday/));
    expect(screen.getByRole('region', { name: 'Open mail' })).toBeTruthy();

    expect(window.talaria?.handleBack()).toBe(true);
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Open mail' })).toBeNull());
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Mail');

    expect(window.talaria?.handleBack()).toBe(true);
    await waitFor(() =>
      expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Saturday 26 December'),
    );
    expect(window.talaria?.handleBack()).toBe(false);
  });

  it('answers a browser Back the same way', async () => {
    const { user } = await renderApp({}, 390);
    await user.click(within(places()).getByRole('button', { name: 'Mail' }));
    window.dispatchEvent(new PopStateEvent('popstate'));
    await waitFor(() =>
      expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Saturday 26 December'),
    );
  });

  it('tells the host which theme is showing', async () => {
    await renderApp({ settings: { theme: 'dark' } });
    expect(window.talaria?.theme).toBe('dark');
  });
});

describe('an engine that stops answering', () => {
  it('leaves what was known, labelled and read-only', async () => {
    const { engine } = await renderApp();
    engine.stop();
    await screen.findByText('Could not reach the engine.');
    expect(screen.getByText('Lunch on Friday?')).toBeTruthy();
    const button = screen.getByRole('button', { name: 'Reply: Lunch on Friday?' });
    expect((button as HTMLButtonElement).disabled).toBe(true);
  });
});
