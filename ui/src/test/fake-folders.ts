/** A fake of Mail's folders and sorting, laid over the fake engine, with invented mail. */
import type { MailFolder, MailItem, MailSorting } from '../modules/mail/types';
import { type FakeOptions, fakeEngine } from './fake-engine';

export const item = (id: string, who: string, headline: string, detail = ''): MailItem => ({
  id,
  thing: null,
  who,
  domain: 'example.com',
  headline,
  detail,
  at: '2026-12-26T09:00',
  unread: false,
  starred: false,
  files: false,
  count: 1,
  need: null,
  amount: null,
  big: null,
  steps: null,
  state: '',
  code: null,
  place: null,
  done: false,
  dropped: false,
  unsent: false,
  ignored: false,
  facts: [],
  direction: null,
  person: false,
});

type Folder = { id: string; name: string; about: string; icon: string; hidden: boolean };
type Section = { id: string; name: string; about: string };

export type FakeFolders = {
  on?: boolean;
  left?: number;
  notStarted?: boolean;
  /** No AI connection is set up. */
  noAi?: boolean;
  turnedOff?: boolean;
  /** Headers are still being asked of Gmail. */
  checking?: { checked: number; total: number; minutesLeft: number | null };
  unsure?: MailItem[];
  kept?: string[];
  /** There is an Accounts folder, with the section where codes lie. */
  codes?: boolean;
  /** What a preview finds, by the folder's name. */
  preview?: Record<string, MailItem[]>;
};

export function fakeFolders(options: FakeFolders = {}, engine: FakeOptions = {}) {
  const folder = (id: string, name: string, about: string, icon: string): Folder => ({
    id,
    name,
    about,
    icon,
    hidden: false,
  });
  const state = {
    on: options.on ?? false,
    left: options.left ?? 0,
    notStarted: options.notStarted ?? false,
    turnedOff: options.turnedOff ?? false,
    reading: 'on' as 'on' | 'off',
    kept: [...(options.kept ?? [])],
    unsure: [...(options.unsure ?? [])],
    folders: [
      folder('banking', 'Banking', 'Bills, payments and statements', 'bank'),
      folder('shopping', 'Shopping', 'Orders, deliveries and returns', 'bag'),
      folder('travel', 'Travel and tickets', 'Flights, stays and tickets', 'plane'),
      folder('social', 'Social', 'Notices from social sites', 'chat'),
    ],
    sections: {
      banking: [
        { id: 'banking/to-pay', name: 'To pay', about: 'bills to pay' },
        { id: 'banking/payments', name: 'Payments', about: 'money that moved' },
      ],
      shopping: [{ id: 'shopping/arriving', name: 'Arriving', about: 'parcels on the way' }],
      travel: [],
      social: [],
    } as Record<string, Section[]>,
    /** Mail by the section, or the folder without sections, that it lies in. */
    mail: {
      'banking/to-pay': [item('b1', 'Elm Water', 'Water bill due', 'Pay by 3 Jan')],
      'banking/payments': [item('b2', 'Hill Bank', 'Card payment', 'At Corner Shop')],
      'shopping/arriving': [
        item('s1', 'Fern Store', 'Lamp on its way', 'Arrives Tuesday'),
        item('s2', 'Fern Store', 'Order packed', 'A rug'),
      ],
      travel: [item('t1', 'Kite Air', 'Flight to Goa', 'Sat 9 Jan')],
    } as Record<string, MailItem[]>,
  };

  if (options.codes) {
    state.folders.push(folder('accounts', 'Accounts', 'Sign-ins and notices', 'key'));
    state.sections.accounts = [
      { id: 'accounts/notices', name: 'Notices', about: 'notices' },
      { id: 'accounts/codes', name: 'Codes', about: 'codes' },
    ];
  }

  const places = (id: string) =>
    state.sections[id]?.length ? state.sections[id].map((s) => s.id) : [id];
  const within = (id: string) => places(id).flatMap((p) => state.mail[p] ?? []);
  const named = (id: string) =>
    state.folders.find((f) => f.id === id) ??
    Object.values(state.sections)
      .flat()
      .find((s) => s.id === id)!;

  const overview = (): MailFolder[] =>
    state.folders.map((f) => ({
      ...f,
      form: 'mail',
      folded: false,
      count: within(f.id).length,
      fresh: 0,
      line: '',
      senders: [],
      sections: (state.sections[f.id] ?? []).map((s) => ({
        ...s,
        form: 'mail',
        folded: false,
        hidden: false,
        count: (state.mail[s.id] ?? []).length,
        fresh: 0,
      })),
    }));

  const sorting = (): MailSorting => ({
    on: state.on,
    left: state.left,
    notStarted: state.notStarted,
    turnedOff: state.turnedOff,
    reading: { state: options.checking ? 'waiting_for_gmail' : state.reading },
    checked: 0,
    total: 0,
    minutesLeft: null,
    ...options.checking,
    folders: state.folders.map((f) => ({
      id: f.id,
      name: f.name,
      count: within(f.id).length,
      items: within(f.id).slice(0, 5),
    })),
    unsure: state.unsure.slice(0, 5),
    unsureCount: state.unsure.length,
    kept: state.kept,
    ai: { requests: 4, usd: 0.031 },
  });

  function query(name: string, input: Record<string, string>): unknown {
    if (name === 'sorting') return sorting();
    if (name === 'overview')
      return {
        mailbox: { address: 'sam@example.com', status: { state: 'ready' }, checkedAt: null },
        sorting: {
          on: state.on,
          left: state.left,
          notStarted: state.notStarted,
          turnedOff: state.turnedOff,
        },
        reading: { state: state.reading },
        needs: 0,
        folders: state.on ? overview() : [],
      };
    if (name === 'folder') {
      const f = state.folders.find((x) => x.id === input.id)!;
      const sections = state.sections[f.id]?.length ? state.sections[f.id]! : [f];
      return {
        id: f.id,
        name: f.name,
        about: f.about,
        sections: sections.map((s) => ({
          id: s.id,
          name: s.name,
          about: s.about,
          form: 'mail',
          folded: false,
          items: [],
          more: 0,
        })),
      };
    }
    if (name === 'folder_preview') {
      const of = input.name ?? state.folders.find((f) => f.id === input.id)?.name ?? '';
      return { ready: true, items: options.preview?.[of] ?? [], noAi: !!options.noAi };
    }
    return undefined;
  }

  /** Takes mails out of wherever they lie. */
  function take(ids: string[]): MailItem[] {
    const taken = state.unsure.filter((m) => ids.includes(m.id));
    state.unsure = state.unsure.filter((m) => !ids.includes(m.id));
    for (const [place, mail] of Object.entries(state.mail)) {
      taken.push(...mail.filter((m) => ids.includes(m.id)));
      state.mail[place] = mail.filter((m) => !ids.includes(m.id));
    }
    return taken;
  }
  const put = (place: string, mail: MailItem[]) => {
    state.mail[place] = [...(state.mail[place] ?? []), ...mail];
  };
  const refuse = (message: string) => ({ code: 'validation', message, details: null });

  // biome-ignore lint/suspicious/noExplicitAny: each action reads its own input.
  function act(name: string, input: any): string | undefined {
    if (name === 'move') {
      put(input.section, take(input.ids));
      return `Moved to ${named(input.section).name}.${input.only ? '' : ' 3 more like it too.'}`;
    }
    if (name === 'folder_save') {
      if (state.folders.some((f) => f.id !== input.id && f.name === input.name))
        throw refuse('Another one there has that name.');
      if (input.id) {
        Object.assign(named(input.id), { name: input.name, about: input.about });
        return 'Folder changed.';
      }
      const id = input.name.toLowerCase();
      state.folders.push(folder(id, input.name, input.about, ''));
      state.sections[id] = [];
      put(id, take(input.ids ?? []));
      return 'Folder added.';
    }
    if (name === 'folder_merge') {
      put(places(input.into)[0]!, take(within(input.from).map((m) => m.id)));
      state.folders = state.folders.filter((f) => f.id !== input.from);
      for (const [f, sections] of Object.entries(state.sections))
        state.sections[f] = sections.filter((s) => s.id !== input.from);
      return 'Folders merged.';
    }
    if (name === 'folder_order') {
      const found = state.folders.find((f) => f.id === input.id);
      if (found) {
        state.folders.splice(state.folders.indexOf(found), 1);
        const at = state.folders.findIndex((f) => f.id === input.before);
        state.folders.splice(at < 0 ? state.folders.length : at, 0, found);
      } else {
        const section = named(input.id) as Section;
        for (const [f, sections] of Object.entries(state.sections))
          state.sections[f] = sections.filter((s) => s.id !== input.id);
        state.sections[input.parent]!.push(section);
      }
      return 'Folder moved.';
    }
    if (name === 'folder_hide') {
      (named(input.id) as Folder).hidden = input.on;
      return input.on ? 'Folder hidden.' : 'Folder shown.';
    }
    if (name === 'folder_remove') {
      if (within(input.id).length) throw refuse('Move what is in it first, or merge it.');
      state.folders = state.folders.filter((f) => f.id !== input.id);
      return 'Folder removed.';
    }
    if (name === 'sorting_start') {
      state.notStarted = false;
      return 'Started reading mail.';
    }
    if (name === 'sorting_again') return 'Sorting again.';
    if (name === 'sorting_on' || name === 'sorting_off') {
      state.on = name === 'sorting_on';
      return state.on ? 'Sorting turned on.' : 'Sorting turned off.';
    }
    if (name === 'keep_from_ai') {
      state.kept = state.kept.filter((a) => a !== input.address);
      if (input.on) state.kept.push(input.address);
      return input.on ? 'Sender kept from AI.' : 'Sender may go to AI.';
    }
    return undefined;
  }

  const fake = fakeEngine(engine);
  const send = fake.transport.send;
  /** The changes asked of folders and sorting. */
  const acts: { name: string; input: unknown }[] = [];
  fake.transport.send = async (method, params) => {
    const p = params as { module?: string; name?: string; input?: Record<string, string> };
    if (p?.module === 'mail' && method === 'module_query') {
      const found = query(p.name!, p.input ?? {});
      if (found !== undefined) return structuredClone(found);
    }
    const setting = params as { id?: string; key?: string; value?: unknown };
    if (method === 'module_setting_set' && setting.key === 'reading') {
      state.reading = setting.value ? 'on' : 'off';
    }
    if (p?.module === 'mail' && method === 'module_act') {
      const message = act(p.name!, p.input);
      if (message !== undefined) {
        acts.push({ name: p.name!, input: p.input });
        return { message, undo: { module: 'mail', token: `f${acts.length}` } };
      }
    }
    return send(method, params);
  };
  return { engine: fake, acts, state };
}
