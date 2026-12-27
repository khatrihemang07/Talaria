/** Mail's screen: its folders and their pages, the summary, selecting, and the keys. */
import { fireEvent, screen, waitFor, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import { type FakeOptions, fakeEngine, PHONE } from '../../test/fake-engine';
import { type FakeMail, type FakeRecord, mailThread } from '../../test/fake-mail';
import { changes, mailRow, places, renderApp, settle } from '../../test/render';

const need = (why: string, say: string, by = '2026-12-28') => ({ why, say, by });

const records: Record<string, FakeRecord> = {
  bill: {
    section: 'banking/to-pay',
    who: 'Copperleaf Bank',
    headline: 'Pay ₹18,240 by 5 January',
    detail: 'December card bill',
    amount: '₹18,240',
    need: need('money', 'Due 5 Jan', '2027-01-05'),
    big: { over: 'Due 5 Jan', big: '₹18,240', under: '', tone: 'wait' },
    summary: 'December card bill. Auto pay is off. ₹18,240.',
    facts: [
      ['Amount', '₹18,240'],
      ['Card', 'ending 4471'],
      ['Code', '999111'],
    ],
  },
  emi: {
    section: 'banking/to-pay',
    who: 'Northwind Loans',
    headline: 'EMI due',
    amount: '₹2,000',
    need: need('money', 'Due Tue', '2026-12-29'),
  },
  paid: {
    section: 'banking/payments',
    who: 'Lumen Energy',
    headline: 'Electricity paid',
    amount: '₹2,140',
  },
  order: {
    section: 'shopping/arriving',
    who: 'Cobalt Street',
    headline: 'Headphones arrive tomorrow',
    thing: {
      id: 'thing-1',
      kind: 'order',
      title: 'Headphones',
      who: 'Cobalt Street',
      state: 'shipped',
      steps: [
        { name: 'Ordered', at: '21 Dec', done: true },
        { name: 'Delivered', at: '', done: false },
      ],
    },
  },
  code: {
    section: 'accounts/codes',
    who: 'Globex',
    headline: 'Sign-in code',
    code: '482913',
    big: { over: 'Sign-in code', big: '482913', under: '', tone: 'none' },
  },
  sale: { section: 'shopping/offers', who: 'Thistle', headline: 'Sale: up to 40% off' },
};

const THREADS = [
  ['bill', 'Copperleaf Bank', 'Your card bill'],
  ['emi', 'Northwind Loans', 'EMI reminder'],
  ['paid', 'Lumen Energy', 'Receipt'],
  ['order', 'Cobalt Street', 'Order shipped'],
  ['code', 'Globex', 'Your code'],
  ['sale', 'Thistle', 'Year end'],
  ['odd', 'Quill and Co', 'A note'],
  ['odd2', 'Rho Post', 'Another note'],
] as const;

async function inMail(mail: FakeMail = {}, options: FakeOptions = {}, width = 1440) {
  const threads = THREADS.map(([id, from, subject]) => mailThread(id, from, subject));
  const engine = fakeEngine({ modules: ['mail'], ...options, mail: { threads, records, ...mail } });
  const app = await renderApp({}, width, engine);
  await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
  await screen.findByRole('heading', { level: 2, name: 'Inbox' });
  return app;
}
const side = () => within(screen.getByRole('navigation', { name: 'Mail places' }));
const folder = async (app: Awaited<ReturnType<typeof inMail>>, name: string) => {
  await app.user.click(side().getByRole('button', { name: new RegExp(`^${name}`) }));
  await screen.findByRole('heading', { level: 2, name });
};
const summary = () => screen.getByRole('complementary', { name: 'Summary' });
const done = (app: Awaited<ReturnType<typeof inMail>>, name: string) =>
  changes(app.engine)
    .map((c) => c.params as unknown as { name: string; input: unknown })
    .filter((p) => p.name === name)
    .map((p) => p.input);
const selected = () =>
  document.querySelector('.f-row.is-sel [data-item]')?.getAttribute('data-item');

describe('the screen', () => {
  it('takes the window: the sidebar is a strip there and only there, and no setting changes', async () => {
    const app = await inMail();
    expect(document.body.classList.contains('is-mini')).toBe(true);
    expect(document.querySelector('.band')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Expand sidebar' }));
    expect(document.body.classList.contains('is-mini')).toBe(false);
    await app.user.click(within(places()).getByRole('button', { name: /^Home/ }));
    await app.user.click(within(places()).getByRole('button', { name: /^Mail/ }));
    expect(document.body.classList.contains('is-mini')).toBe(true);
    expect(app.engine.calls.filter((c) => c.method === 'settings_set')).toEqual([]);
  });

  it('shows what needs the user, what nobody could place, and a row a folder', async () => {
    await inMail();
    const todo = await screen.findByRole('region', { name: 'To do' });
    expect(within(todo).getByRole('button', { name: 'Mark paid, Copperleaf Bank' })).toBeTruthy();
    const unsure = screen.getByRole('region', { name: 'Not sure where this goes' });
    expect(unsure.textContent).toContain('A note');
    const folders = screen.getByRole('region', { name: 'Folders' });
    expect(folders.textContent).toContain('Banking');
    expect(folders.textContent).toContain('Shopping');
  });
});

describe('a folder’s page', () => {
  it('adds up what is to pay and shows what was spent by day', async () => {
    const app = await inMail();
    await folder(app, 'Banking');
    const pay = screen.getByRole('region', { name: 'To pay' });
    expect(pay.textContent).toContain('₹20,240');
    const spent = screen.getByRole('region', { name: 'Spent this week' });
    expect(within(spent).getByRole('img').getAttribute('aria-label')).toContain('Today ₹2,140');
  });

  it('shows an order with its steps, and offers closed until asked for', async () => {
    const app = await inMail();
    await folder(app, 'Shopping');
    expect(screen.getByRole('img', { name: /^Shipped\. Ordered done 21 Dec/ })).toBeTruthy();
    expect(screen.queryByText('Sale: up to 40% off')).toBeNull();
    await app.user.click(screen.getByRole('button', { name: 'Show Offers, 1' }));
    expect(screen.getByText('Sale: up to 40% off')).toBeTruthy();
    await app.user.click(screen.getByRole('button', { name: 'Archive all' }));
    await waitFor(() => expect(done(app, 'archive')).toEqual([{ ids: ['sale'] }]));
  });
});

describe('the summary', () => {
  it('says the large fact once, and never a code from the facts', async () => {
    const app = await inMail();
    await folder(app, 'Banking');
    await app.user.click(mailRow(/Copperleaf Bank/));
    await app.user.keyboard('{Escape}');
    await waitFor(() => expect(summary().textContent).toContain('Auto pay is off.'));
    const said = summary().textContent!;
    expect(said.split('₹18,240')).toHaveLength(2);
    expect(said).not.toContain('December card bill.');
    expect(said).toContain('ending 4471');
    expect(said).not.toContain('999111');
  });

  it('follows the selection without marking anything read', async () => {
    const app = await inMail();
    await waitFor(() => expect(selected()).toBeTruthy());
    const first = selected();
    await app.user.keyboard('j');
    await app.user.keyboard('j');
    await waitFor(() => expect(selected()).not.toBe(first));
    expect(app.engine.calls.filter((c) => c.method === 'module_act')).toEqual([]);
  });
});

describe('finishing a row', () => {
  it('selects the next, and Undo brings the row back and selects it', async () => {
    const app = await inMail();
    await waitFor(() => expect(selected()).toBe('bill'));
    await app.user.keyboard('e');
    await waitFor(() => expect(selected()).toBe('emi'));
    await settle();
    await app.user.click(await screen.findByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(selected()).toBe('bill'));
  });

  it('keeps the focus on the selected row when a key finishes with one', async () => {
    const app = await inMail();
    await waitFor(() => expect(selected()).toBe('bill'));
    const focused = () => (document.activeElement as HTMLElement).dataset.item;
    await app.user.keyboard('j');
    expect(focused()).toBe('bill');
    await app.user.keyboard('e');
    await waitFor(() => expect(focused()).toBe('emi'));
    await settle();
    await app.user.keyboard('z');
    await waitFor(() => expect(focused()).toBe('bill'));
    expect(selected()).toBe('bill');
  });

  it('opens the next mail when the open one is finished with', async () => {
    const app = await inMail();
    await app.user.click(mailRow(/A note/));
    const open = () => screen.getByRole('region', { name: 'Open mail' });
    await within(open()).findByText('Hello, this is Quill and Co.');
    await settle();
    await app.user.keyboard('e');
    await within(open()).findByText('Hello, this is Rho Post.');
  });

  it('picks the rows between with Shift and X', async () => {
    const app = await inMail();
    await waitFor(() => expect(selected()).toBe('bill'));
    await app.user.keyboard('xjjj{Shift>}X{/Shift}');
    expect(screen.getByRole('toolbar', { name: 'Picked mails' }).textContent).toContain('3 picked');
  });

  it('lets go of what was picked once it has moved', async () => {
    const app = await inMail();
    await app.user.click(screen.getByRole('button', { name: /^Pick .*A note/ }));
    const bar = screen.getByRole('toolbar', { name: 'Picked mails' });
    await app.user.click(within(bar).getByRole('button', { name: 'Move' }));
    const picker = await screen.findByRole('dialog');
    await app.user.click(await within(picker).findByRole('button', { name: 'People' }));
    await waitFor(() => expect(screen.queryByRole('toolbar', { name: 'Picked mails' })).toBeNull());
  });

  it('acts on all that is picked at once', async () => {
    const app = await inMail();
    await app.user.click(screen.getByRole('button', { name: /^Pick .*A note/ }));
    await app.user.click(screen.getByRole('button', { name: /^Pick .*Another note/ }));
    const bar = screen.getByRole('toolbar', { name: 'Picked mails' });
    expect(bar.textContent).toContain('2 picked');
    await app.user.click(within(bar).getByRole('button', { name: 'Trash' }));
    await waitFor(() => expect(done(app, 'trash')).toEqual([{ ids: ['odd', 'odd2'] }]));
  });
});

describe('a code', () => {
  it('is copied from its row, and is in no message and nowhere kept', async () => {
    const app = await inMail();
    const write = vi.fn(async () => {});
    Object.defineProperty(navigator, 'clipboard', {
      value: { writeText: write },
      configurable: true,
    });
    await folder(app, 'Accounts');
    const row = document.querySelector<HTMLElement>('[data-row="code"]')!;
    await app.user.click(within(row).getByRole('button', { name: 'Copy code' }));
    expect(write).toHaveBeenCalledWith('482913');
    await screen.findByText('Copied.');
    expect(document.querySelector('.toasts')?.textContent).not.toContain('482913');
    expect(JSON.stringify(localStorage)).not.toContain('482913');
  });

  it('is not shown once changes are off', async () => {
    const app = await inMail({}, { device: PHONE }, 390);
    await app.user.click(screen.getByRole('button', { name: 'Folders' }));
    await folder(app, 'Accounts');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await screen.findByRole('button', { name: 'Copy code' });
    app.engine.drop();
    app.engine.changed();
    await screen.findByText(/Your Mac is not answering/);
    expect(screen.queryByRole('button', { name: 'Copy code' })).toBeNull();
    expect(screen.queryByText('482913')).toBeNull();
  });
});

describe('search and the plain lists', () => {
  it('finds what was read, and says when nothing does', async () => {
    const app = await inMail();
    await app.user.keyboard('/');
    const field = await screen.findByRole('searchbox', { name: 'Search mail' });
    await app.user.type(field, 'headphones');
    await waitFor(() => expect(mailRow(/Headphones arrive tomorrow/)).toBeTruthy());
    await app.user.clear(field);
    await app.user.type(field, 'zzz');
    await screen.findByText('Nothing found. Try fewer words.');
  });

  it('says what an empty list is for', async () => {
    const app = await inMail();
    await app.user.click(side().getByRole('button', { name: 'Starred' }));
    await screen.findByText('Star a mail to keep it here.');
  });
});

describe('the box', () => {
  it('keeps the words with the mail', async () => {
    const app = await inMail();
    await app.user.click(mailRow(/A note/));
    const open = within(screen.getByRole('region', { name: 'Open mail' }));
    await open.findByText('Hello, this is Quill and Co.');
    await app.user.type(
      await open.findByRole('textbox', { name: 'Ask, or say what you decided' }),
      'Ask on Monday{Enter}',
    );
    await waitFor(() => expect(done(app, 'say')).toEqual([{ id: 'odd', text: 'Ask on Monday' }]));
  });
});

describe('a phone', () => {
  const phone = () => inMail({}, { device: PHONE }, 390);
  const open = () => screen.getByRole('region', { name: 'Open mail' });
  const swipe = (dx: number, dy: number) => {
    const body = open().querySelector('.f-pscroll')!;
    const at = (x: number, y: number) => ({ touches: [{ clientX: x, clientY: y }] });
    fireEvent.touchStart(body, at(200, 200));
    fireEvent.touchMove(body, at(200 + dx, 200 + dy));
    fireEvent.touchEnd(body, { touches: [] });
  };

  it('has its folders in a drawer, which Back closes before anything else', async () => {
    const app = await phone();
    await app.user.click(screen.getByRole('button', { name: 'Folders' }));
    screen.getByRole('dialog', { name: 'Folders' });
    window.talaria?.handleBack();
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    screen.getByRole('heading', { level: 2, name: 'Inbox' });
  });

  it('pushes the drawer back with a swipe to the left, not with a scroll', async () => {
    const app = await phone();
    await app.user.click(screen.getByRole('button', { name: 'Folders' }));
    const drawer = screen.getByRole('dialog', { name: 'Folders' });
    const push = (dx: number, dy: number) => {
      fireEvent.touchStart(drawer, { touches: [{ clientX: 250, clientY: 300 }] });
      fireEvent.touchEnd(drawer, { changedTouches: [{ clientX: 250 + dx, clientY: 300 + dy }] });
    };
    push(-80, 200);
    screen.getByRole('dialog', { name: 'Folders' });
    push(-150, 10);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('goes to the subject on the keyboard’s Next', async () => {
    const app = await phone();
    await app.user.click(screen.getByRole('button', { name: 'Write a mail' }));
    fireEvent.keyDown(await screen.findByRole('textbox', { name: 'To' }), { key: 'Enter' });
    expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Subject' }));
  });

  it('adds a folder from the drawer at its form, where Next goes to the sentence', async () => {
    const app = await phone();
    await app.user.click(screen.getByRole('button', { name: 'Folders' }));
    await app.user.click(screen.getByRole('button', { name: 'Add folder' }));
    const name = await screen.findByRole('textbox', { name: 'Name' });
    await app.user.type(name, 'Trips');
    fireEvent.keyDown(name, { key: 'Enter' });
    expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'What goes in it' }));
  });

  it('turns to the next mail on a level swipe, never on a scroll', async () => {
    const app = await phone();
    await app.user.click(mailRow(/A note/));
    await within(open()).findByText('Hello, this is Quill and Co.');
    swipe(-100, 90);
    swipe(-40, 0);
    expect(within(open()).getByText('Hello, this is Quill and Co.')).toBeTruthy();
    swipe(-120, 10);
    await within(open()).findByText('Hello, this is Rho Post.');
  });

  it('closes an open mail on Back, and keeps the list beneath', async () => {
    const app = await phone();
    await app.user.click(mailRow(/A note/));
    await within(open()).findByText('Hello, this is Quill and Co.');
    window.talaria?.handleBack();
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Open mail' })).toBeNull());
    expect(mailRow(/A note/)).toBeTruthy();
  });
});

describe('what the engine knows', () => {
  const read: Record<string, FakeRecord> = {
    ...records,
    odd: {
      section: 'people',
      who: 'Quill',
      headline: 'Answer Quill',
      need: need('job', 'Asks your notice period'),
      person: true,
      questions: ['What is the role?'],
    },
    paid: { ...records.paid, direction: 'out' },
    emi: { section: 'banking/payments', headline: 'Refund', amount: '₹500', direction: 'in' },
    odd2: {
      section: 'accounts/signins',
      headline: 'Was this you?',
      need: need('news', 'Was this you?'),
    },
  };

  it('offers a person a reply, and a sign-in “It was me” or “Not me”', async () => {
    const app = await inMail({ records: read });
    const todo = await screen.findByRole('region', { name: 'To do' });
    expect(within(todo).getByRole('button', { name: 'Reply' })).toBeTruthy();
    await app.user.click(within(todo).getByRole('button', { name: 'It was me' }));
    await waitFor(() => expect(done(app, 'done')).toEqual([{ ids: ['odd2'] }]));
  });

  it('keeps a sign-in that was not the user’s, and says what to do', async () => {
    const app = await inMail({ records: read });
    await app.user.click(mailRow(/Was this you\?/));
    const open = within(screen.getByRole('region', { name: 'Open mail' }));
    await app.user.click(await open.findByRole('button', { name: 'Not me' }));
    expect(open.getByText(/Change your password at the service/)).toBeTruthy();
    expect(done(app, 'done')).toEqual([]);
  });

  it('asks a suggested question with a press', async () => {
    const app = await inMail({ records: read });
    await app.user.click(mailRow(/Answer Quill/));
    await app.user.keyboard('{Escape}');
    await app.user.click(
      await within(summary()).findByRole('button', { name: 'What is the role?' }),
    );
    await waitFor(() =>
      expect(done(app, 'say')).toEqual([{ id: 'odd', text: 'What is the role?' }]),
    );
  });

  it('counts only money that went out', async () => {
    const app = await inMail({ records: read });
    await folder(app, 'Banking');
    const spent = screen.getByRole('region', { name: 'Spent this week' });
    expect(spent.textContent).toContain('₹2,140');
    expect(spent.textContent).not.toContain('₹2,640');
  });

  it('says when AI does not read new mail, and why', async () => {
    await inMail({ reading: { state: 'failing', reason: 'The service refused.' } });
    const banner = await screen.findByText('AI is not reading new mail.');
    expect(banner.parentElement?.textContent).toContain('The service refused.');
  });
});
