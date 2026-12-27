/** Long pages: summary rows that open subpages, and the ways back. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, onTestFinished } from 'vitest';
import { applyWaiting } from '../test/fake-apply';
import type { FakeOptions } from '../test/fake-engine';
import { dialog, renderApp } from '../test/render';

const ALL: FakeOptions = { modules: ['mail', 'apply', 'money'] };
const settings = () => within(dialog('Settings'));
const title = () => settings().getAllByRole('heading', { level: 2 })[0]?.textContent;
const row = (name: RegExp) => settings().getByRole('button', { name });
const open = async (page: string, options: FakeOptions = ALL, width = 1440) => {
  const app = await renderApp(options, width);
  if (width < 700) {
    await app.user.click(screen.getByRole('button', { name: 'More' }));
    await app.user.click(screen.getByRole('menuitem', { name: 'Settings' }));
  } else await app.user.click(screen.getByRole('button', { name: 'Settings' }));
  await app.user.click(settings().getByRole('button', { name: page }));
  return app;
};
const focused = (element: () => HTMLElement) =>
  waitFor(() => expect(document.activeElement).toBe(element()));

describe('a summary row', () => {
  it.each([
    ['General', [/^Shortcuts, /]],
    ['AI', [/^Usage, No requests this month$/]],
    [
      'Auto Apply',
      [
        /^Profile, \d+ facts, 1 to settle, 1 to fill$/,
        /^Limits, Up to 3 years, India, remote, graduated 2025$/,
        /^Resumes, 2, usual: General$/,
        /^Sign-ins, 1 site$/,
      ],
    ],
    ['Mail', [/^Google account, sam@example\.com\. Connected\./]],
  ])('on %s says what its subpage holds', async (page, rows) => {
    await open(page);
    for (const name of rows) await waitFor(() => expect(row(name)).toBeTruthy());
  });

  const unlimited = { maxYears: null, places: [], remote: true, graduationYear: null };
  it.each([
    [{ ...unlimited, graduationYear: 2025 }, 'Remote, graduated 2025'],
    [{ ...unlimited, remote: false }, 'No remote'],
    [unlimited, 'None set'],
  ])('says of the limits %o: %s', async (limits, said) => {
    await open('Auto Apply', { modules: ['apply'], apply: { profile: { limits } } });
    await waitFor(() =>
      expect(row(/^Limits, /).getAttribute('aria-label')).toBe(`Limits, ${said}`),
    );
  });

  it('says Not connected, before the rest of the Mail page', async () => {
    await open('Mail', {
      modules: ['mail'],
      mail: { mailbox: { status: { state: 'disconnected', reason: null }, address: null } },
    });
    const google = row(/^Google account, Not connected$/);
    const check = settings().getByRole('combobox', { name: 'Check for mail' });
    expect(google.compareDocumentPosition(check)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(settings().queryByRole('button', { name: 'Check now' })).toBeNull();
    expect(settings().queryByRole('button', { name: 'Choose client file' })).toBeNull();
  });

  it('says that Google signed the account out', async () => {
    await open('Mail', {
      modules: ['mail'],
      mail: { mailbox: { status: { state: 'signed_out', reason: 'Google ended it.' } } },
    });
    expect(row(/^Google account, Signed out\. Google ended it\./)).toBeTruthy();
  });
});

describe('the Mail page', () => {
  it('checks for mail there, groups what is about writing, and keeps the account apart', async () => {
    const app = await open('Mail');
    await app.user.click(settings().getByRole('button', { name: 'Check now' }));
    const writing = await settings().findByRole('heading', { name: 'Writing' });
    const group = within(writing.parentElement!);
    expect(group.getByRole('textbox', { name: 'Signature' })).toBeTruthy();
    expect(group.getByRole('radiogroup', { name: 'Writing tone' })).toBeTruthy();
    expect(settings().queryByRole('button', { name: 'Disconnect' })).toBeNull();
    await app.user.click(row(/^Google account/));
    expect(settings().getByRole('button', { name: 'Disconnect' })).toBeTruthy();
    expect(settings().queryByRole('button', { name: 'Check now' })).toBeNull();
  });

  it('keeps what is half typed when its subpage is opened', async () => {
    const app = await open('Mail');
    const field = await settings().findByRole('textbox', { name: 'Signature' });
    await app.user.type(field, ' Q');
    await app.user.click(row(/^Google account/));
    await waitFor(() =>
      expect(app.engine.calls.filter((c) => c.method === 'module_setting_set')).toHaveLength(1),
    );
    await app.user.click(settings().getByRole('button', { name: 'Back to Mail' }));
    const again = await settings().findByRole('textbox', { name: 'Signature' });
    expect((again as HTMLInputElement).value).toBe('Sam Q');
  });
});

describe('a subpage', () => {
  it('has its name over it, keeps its page current, and goes back to the row', async () => {
    const app = await open('Auto Apply');
    await app.user.click(row(/^Limits/));
    expect(title()).toBe('Limits');
    expect(row(/^Auto Apply/).getAttribute('aria-current')).toBe('page');
    expect(settings().queryByRole('switch', { name: 'Auto Apply module' })).toBeNull();
    const back = () => settings().getByRole('button', { name: 'Back to Auto Apply' });
    await focused(back);
    await app.user.click(back());
    expect(title()).toBe('Auto Apply');
    await focused(() => row(/^Limits/));
  });

  it("goes back by the system's Back, and then closes", async () => {
    const app = await open('AI');
    await app.user.click(row(/^Usage/));
    window.talaria?.handleBack();
    await focused(() => row(/^Usage/));
    window.talaria?.handleBack();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('closes with Settings on Escape', async () => {
    const app = await open('AI');
    await app.user.click(row(/^Usage/));
    await app.user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('pushes over its page on a phone, and Back takes one step at a time', async () => {
    const app = await open('Auto Apply', ALL, 390);
    await app.user.click(row(/^Resumes/));
    const back = () => settings().getByRole('button', { name: 'Back to Auto Apply' });
    await focused(back);
    for (const step of [
      () => app.user.click(back()),
      async () => void window.talaria?.handleBack(),
    ]) {
      await step();
      await focused(() => row(/^Resumes/));
      await app.user.click(row(/^Resumes/));
    }
    window.talaria?.handleBack();
    await focused(() => row(/^Resumes/));
    window.talaria?.handleBack();
    await focused(() => settings().getByRole('button', { name: 'Auto Apply' }));
    window.talaria?.handleBack();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('is left for its page once a profile has been imported, where the import waits', async () => {
    const app = await open('Auto Apply');
    await app.user.click(row(/^Profile/));
    const file = new File(['{}'], 'profile.json', { type: 'application/json' });
    fireEvent.change(settings().getByLabelText('Profile file'), { target: { files: [file] } });
    await settings().findByRole('region', { name: 'Imported profile' });
    expect(title()).toBe('Auto Apply');
  });

  it('keeps a waiting import on the page, whatever is opened', async () => {
    const app = await open('Auto Apply', {
      ...ALL,
      apply: { profile: { waiting: applyWaiting() } },
    });
    await app.user.click(row(/^Limits/));
    await app.user.click(settings().getByRole('button', { name: 'Back to Auto Apply' }));
    expect(settings().getByRole('region', { name: 'Imported profile' })).toBeTruthy();
  });

  it('leaves a half filled AI form as it was', async () => {
    const app = await open('AI');
    await app.user.click(await settings().findByRole('button', { name: 'Add connection' }));
    await app.user.type(settings().getByLabelText('Name'), 'Half typed');
    await app.user.click(row(/^Usage/));
    await app.user.click(settings().getByRole('button', { name: 'Back to AI' }));
    expect((settings().getByLabelText('Name') as HTMLInputElement).value).toBe('Half typed');
  });
});

describe('search', () => {
  // The browser would send the same Enter on to the Back button the focus has just moved to.
  it('keeps the Enter that opens a subpage to itself', async () => {
    const app = await open('Appearance');
    await app.user.type(settings().getByRole('searchbox'), 'sign-ins');
    expect(await fireEvent.keyDown(settings().getByRole('searchbox'), { key: 'Enter' })).toBe(
      false,
    );
    await waitFor(() => expect(title()).toBe('Sign-ins'));
  });

  it.each([
    ['limits', /^Limits.*Auto Apply/, 'Limits'],
    ['google', /^Google account.*Mail/, 'Google account'],
    ['usage', /^Usage.*AI/, 'Usage'],
    ['shortcuts', /^Shortcuts.*General/, 'Shortcuts'],
  ])('for %s opens the subpage that holds it', async (words, hit, name) => {
    const app = await open('Appearance');
    await app.user.type(settings().getByRole('searchbox'), words);
    await app.user.click(settings().getByRole('button', { name: hit }));
    expect(title()).toBe(name);
    await waitFor(() =>
      expect(dialog('Settings').querySelector(`.sbody [data-set="${name}"]`)).not.toBeNull(),
    );
    await waitFor(() =>
      expect(dialog('Settings').querySelector('.spane')!.contains(document.activeElement)).toBe(
        true,
      ),
    );
  });
});

describe('what search found', () => {
  const find = async (app: Awaited<ReturnType<typeof open>>, words: string, hit: RegExp) => {
    await app.user.type(settings().getByRole('searchbox'), words);
    await app.user.click(settings().getByRole('button', { name: hit }));
  };
  const marked = (name: string) =>
    dialog('Settings').querySelector(`.sbody [data-set="${name}"]`)!.classList.contains('marked');

  it('is lit up, the engine too, and not again on coming back', async () => {
    const app = await open('Appearance');
    await find(app, 'engine', /^Engine.*Devices/);
    await waitFor(() => expect(marked('Engine')).toBe(true));
    await app.user.click(settings().getByRole('button', { name: 'Appearance' }));
    await app.user.click(settings().getByRole('button', { name: 'Devices' }));
    await new Promise((r) => setTimeout(r, 20));
    expect(marked('Engine')).toBe(false);
  });

  it('leaves nothing lit for later when it is a whole subpage', async () => {
    const app = await open('Appearance');
    await find(app, 'usage', /^Usage.*AI/);
    await app.user.click(settings().getByRole('button', { name: 'Back to AI' }));
    await app.user.click(await settings().findByRole('button', { name: /^Usage, / }));
    await new Promise((r) => setTimeout(r, 20));
    expect(marked('Usage')).toBe(false);
  });
});

describe('a half filled AI form', () => {
  it('is scrolled to on a fresh visit, not on coming back from a subpage', async () => {
    const scrolled: Element[] = [];
    Element.prototype.scrollIntoView = function (this: Element) {
      scrolled.push(this);
    };
    onTestFinished(() => {
      delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    });
    const forms = () => scrolled.filter((e) => e.matches('[data-ai="form"]')).length;
    const settle = () => new Promise((r) => setTimeout(r, 30));

    const app = await open('AI', ALL, 900);
    await app.user.click(await settings().findByRole('button', { name: 'Add connection' }));
    await app.user.click(row(/^Usage/));
    await app.user.click(settings().getByRole('button', { name: 'Back to AI' }));
    await settle();
    expect(forms()).toBe(0);
    expect(document.activeElement).toBe(row(/^Usage/));

    await app.user.click(settings().getByRole('button', { name: 'Appearance' }));
    await app.user.click(settings().getByRole('button', { name: 'AI' }));
    await waitFor(() => expect(forms()).toBe(1));
  });
});

describe("a subpage's title", () => {
  it.each([
    ['Auto Apply', 'Profile', 'What forms are answered from.'],
    ['Auto Apply', 'Limits', 'A posting outside these stops'],
    ['Auto Apply', 'Resumes', 'The one that best matches a job is sent'],
    ['Auto Apply', 'Sign-ins', 'Accounts on job sites.'],
    ['AI', 'Usage', 'No AI requests this month.'],
    ['Mail', 'Google account', 'sam@example.com'],
  ])('is not shown a second time on %s, %s', async (page, name, line) => {
    const app = await open(page);
    await app.user.click(await settings().findByRole('button', { name: new RegExp(`^${name}, `) }));
    const under = settings().getByRole('heading', { level: 3, name });
    // Still a heading for a screen reader, but not words on the screen.
    expect(under.classList.contains('sr')).toBe(true);
    await waitFor(() =>
      expect(dialog('Settings').querySelector('.sbody')!.textContent).toContain(line),
    );
  });
});

describe('every setting', () => {
  it('is listed exactly once, across the pages and their subpages', async () => {
    const app = await open('General');
    const seen: string[] = [];
    const take = () => {
      for (const e of dialog('Settings').querySelectorAll('.sbody [data-set]'))
        seen.push(e.getAttribute('data-set')!);
    };
    const pages = [...dialog('Settings').querySelectorAll<HTMLElement>('[data-nav]')];
    for (const page of pages) {
      const id = page.dataset.nav!;
      await app.user.click(page);
      await waitFor(() =>
        expect(
          dialog('Settings').querySelector('.sbody [data-set], .sbody [data-sub]'),
        ).not.toBeNull(),
      );
      await new Promise((r) => setTimeout(r, 20));
      take();
      const subs = () => [...dialog('Settings').querySelectorAll<HTMLElement>('.sbody [data-sub]')];
      for (let i = 0; i < subs().length; i++) {
        await app.user.click(subs()[i]!);
        take();
        await app.user.click(dialog('Settings').querySelector(`[data-nav="${id}"]`)!);
      }
    }
    expect(seen.filter((name, i) => seen.indexOf(name) !== i)).toEqual([]);
    for (const name of [
      'Version',
      'Shortcuts',
      'Text size',
      'Usage',
      'Engine',
      'Data folder',
      'Remove Mail data',
      'Google account',
      'Check for mail',
      'Pause applying',
      'Profile',
      'Limits',
      'Resumes',
      'Sign-ins',
      'Get sign-up codes from Mail',
    ])
      expect(seen).toContain(name);
  });
});
