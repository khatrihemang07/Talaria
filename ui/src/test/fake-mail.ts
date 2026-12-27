/** The fake engine's Mail, with invented mail. */
import type {
  Mailbox,
  MailConversation,
  MailFile,
  MailItem,
  MailList,
  MailMessage,
  MailOverview,
  MailPerson,
  MailRecord,
  MailThing,
  MailTone,
  MailWriting,
} from '../modules/mail/types';

export const ME = 'sam@example.com';

export const person = (name: string, address?: string): MailPerson => ({
  name,
  address: address ?? `${name.split(' ')[0]!.toLowerCase()}@example.com`,
});

export const mailMessage = (
  partial: Partial<MailMessage> & Pick<MailMessage, 'id' | 'from'>,
): MailMessage => ({
  to: [person('Sam Quill', ME)],
  cc: [],
  at: '2026-12-26T09:00',
  mine: false,
  snippet: partial.text ?? '',
  text: '',
  html: null,
  images: 'none',
  files: [],
  delivery: { state: 'sent' },
  ...partial,
});

export const mailFile = (partial: Partial<MailFile> = {}): MailFile => ({
  id: 'f1',
  name: 'plan.pdf',
  mime: 'application/pdf',
  size: 240_000,
  state: { state: 'remote' },
  ...partial,
});

export function mailThread(id: string, from: string, subject: string): MailConversation {
  const who = person(from);
  return {
    id,
    subject,
    unread: true,
    inInbox: true,
    messages: [mailMessage({ id: `${id}-a`, from: who, text: `Hello, this is ${from}.` })],
    replyTo: [who],
    replyAll: [who],
    writing: { state: 'off' },
    written: null,
    gmailUrl: `https://mail.google.com/mail/u/0/#all/${id}`,
  };
}

/** What was read of a conversation, and where it lies: what it says of itself unless told. */
export type FakeRecord = Partial<
  Pick<
    MailItem,
    | 'headline'
    | 'detail'
    | 'who'
    | 'need'
    | 'amount'
    | 'big'
    | 'state'
    | 'code'
    | 'domain'
    | 'direction'
    | 'person'
  >
> &
  Partial<
    Pick<
      MailRecord,
      | 'questions'
      | 'summary'
      | 'facts'
      | 'said'
      | 'done'
      | 'dropped'
      | 'reason'
      | 'offerIgnore'
      | 'keptFromAi'
      | 'unreadable'
    >
  > & {
    section?: string | null;
    /** An order or application it is part of. */
    thing?: Omit<MailThing, 'conversations'>;
  };

/** The starting folders and their sections: id, name, icon, then id, name, form, folded. */
type Start = [string, string, string, [string, string, string, boolean?][]];
export const FOLDERS: Start[] = [
  [
    'jobs',
    'Jobs',
    'briefcase',
    [
      ['to-do', 'To do', 'mail'],
      ['applications', 'Applications', 'thing'],
      ['alerts', 'Alerts', 'offer', true],
    ],
  ],
  [
    'banking',
    'Banking',
    'bank',
    [
      ['to-pay', 'To pay', 'bill'],
      ['payments', 'Payments', 'payment'],
      ['statements', 'Statements', 'mail'],
      ['offers', 'Offers', 'offer', true],
    ],
  ],
  [
    'shopping',
    'Shopping',
    'bag',
    [
      ['arriving', 'Arriving', 'thing'],
      ['delivered', 'Delivered', 'thing'],
      ['offers', 'Offers', 'offer', true],
    ],
  ],
  ['accounts', 'Accounts', 'key', [['codes', 'Codes', 'code']]],
  ['people', 'People', 'people', []],
];

export type FakeMail = {
  /** Whether AI reads new mail. */
  reading?: MailOverview['reading'];
  /** Conversations AI has not read yet, and how many wait in all. */
  unreadYet?: { ids: string[]; waiting: number };
  /** Conversations AI will not read as things stand, and how many in all. */
  unsortedYet?: { ids: string[]; unsorted: number };
  /** Folders that are hidden. */
  hidden?: string[];
  /** Sorting was on and was turned off. */
  turnedOff?: boolean;
  /** Items of a section to a page. */
  sectionPage?: number;
  /** The most of the unsure the inbox lists. */
  cap?: number;
  /** Sorting is on unless said not to be. */
  sorting?: boolean;
  /** By conversation id; without one a conversation is unsure. */
  records?: Record<string, FakeRecord>;
  ai?: boolean;
  mailbox?: Partial<Mailbox>;
  /** Instead of the three short mails. */
  threads?: MailConversation[];
  /** Conversations to a page. */
  page?: number;
  /** A file's bytes, as text, and how many go in one part. */
  bytes?: string;
  part?: number;
};

const missing = () => ({
  code: 'not_found',
  message: 'That mail is no longer here.',
  details: null,
});
const invalid = (message: string) => ({ code: 'validation', message, details: null });

export function fakeMail(options: FakeMail = {}) {
  const threads = structuredClone(
    options.threads ?? [
      mailThread('m1', 'Ada Vale', 'Lunch on Friday?'),
      mailThread('m2', 'Ben Orr', 'Draft contract'),
      mailThread('m3', 'Cleo Park', 'Walk on Sunday'),
    ],
  );
  if (options.ai) for (const t of threads) t.writing = { state: 'ready' };
  const mailbox: Mailbox = {
    address: ME,
    status: { state: 'ready' },
    checkedAt: '2026-12-26T10:15:00',
    ...options.mailbox,
  };
  /** Waiting items dealt with. */
  const done = new Set<string>();
  /** AI's replies on their way, by the mail that took them. */
  const used = new Map<string, MailConversation['written']>();
  let count = 0;

  const find = (id: string) => {
    const found = threads.find((t) => t.id === id);
    if (!found) throw missing();
    return found;
  };
  const holding = (message: string) => {
    for (const thread of threads) {
      const found = thread.messages.find((m) => m.id === message);
      if (found) return { thread, message: found };
    }
    throw missing();
  };
  const fileOf = (input: Record<string, string>) => {
    const found = holding(input.message!).message.files.find((f) => f.id === input.file);
    if (!found) throw missing();
    return found;
  };
  const nameIn = (t: MailConversation) => t.messages.find((m) => !m.mine)?.from.name ?? 'You';

  const records: Record<string, FakeRecord> = structuredClone(options.records ?? {});
  const sorted = options.sorting ?? true;
  const starred = new Set<string>();
  const trashed = new Set<string>();
  const recordOf = (t: MailConversation) => (sorted ? records[t.id] : undefined);
  const placeOf = (t: MailConversation) => recordOf(t)?.section ?? null;
  const failed = (t: MailConversation) =>
    t.messages.some((m) => ['failed', 'held'].includes(m.delivery.state));
  const needOf = (t: MailConversation) => {
    const r = recordOf(t);
    return r?.need && !r.done && !r.dropped ? r.need : null;
  };
  const held = () => threads.filter((t) => !trashed.has(t.id));
  /** Conversations of one thing are one row, shown by the newest. */
  const units = (list: MailConversation[]) => {
    const seen = new Map<string, MailConversation[]>();
    for (const t of list) {
      const key = recordOf(t)?.thing?.id ?? t.id;
      seen.set(key, [...(seen.get(key) ?? []), t]);
    }
    return [...seen].map(([id, of]) => ({ id, of }));
  };
  const item = ({ id, of }: { id: string; of: MailConversation[] }): MailItem => {
    const t = of[0]!;
    const r = recordOf(t);
    const last = t.messages.at(-1)!;
    const from = t.messages.find((m) => !m.mine)?.from.address ?? '';
    return {
      id,
      thing: r?.thing?.id ?? null,
      who: r?.who ?? nameIn(t),
      domain: r?.domain ?? from.split('@')[1] ?? '',
      headline: r?.headline ?? t.subject,
      detail: r?.detail ?? last.snippet,
      at: last.at,
      unread: of.some((x) => x.unread),
      starred: of.some((x) => starred.has(x.id)),
      files: of.some((x) => x.messages.some((m) => m.files.length > 0)),
      count: of.reduce((n, x) => n + x.messages.length, 0),
      need: of.map(needOf).find((n) => n) ?? null,
      amount: r?.amount ?? null,
      big: r?.big ?? null,
      steps: r?.thing?.steps ?? null,
      state: r?.thing?.state ?? r?.state ?? '',
      code: r?.code ?? null,
      place: placeOf(t),
      done: !!r?.done,
      dropped: !!r?.dropped,
      unsent: of.some(failed),
      ignored: false,
      facts: r?.thing ? (r.facts ?? []) : [],
      direction: r?.direction ?? null,
      person: r?.person ?? r?.need?.why === 'person',
    };
  };
  const items = (list: MailConversation[]) => units(list).map(item);
  const within = (section: string) => held().filter((t) => placeOf(t) === section);

  function overview(): MailOverview {
    const connected = mailbox.status.state !== 'disconnected';
    return {
      mailbox,
      reading: options.reading ?? { state: 'on' },
      sorting: { on: sorted, left: 0, notStarted: false, turnedOff: !!options.turnedOff },
      needs: items(held()).filter((i) => i.need).length,
      folders:
        sorted && connected
          ? FOLDERS.map(([id, name, icon, parts]) => {
              const sections = parts.map(([part, label, form, folded]) => ({
                id: `${id}/${part}`,
                name: label,
                about: '',
                form,
                folded: !!folded,
                hidden: false,
                count: items(within(`${id}/${part}`)).length,
                fresh: within(`${id}/${part}`).filter((t) => t.unread).length,
              }));
              const all = items(
                held().filter((t) => placeOf(t) === id || placeOf(t)?.startsWith(`${id}/`)),
              );
              return {
                id,
                name,
                about: `What belongs in ${name}`,
                icon,
                form: 'mail',
                folded: false,
                hidden: !!options.hidden?.includes(id),
                count: all.length,
                fresh: all.filter((i) => i.unread).length,
                line: all[0]?.headline ?? '',
                senders: all.slice(0, 6).map((i) => ({ who: i.who, domain: i.domain })),
                sections,
              };
            })
          : [],
    };
  }

  function folder(id: string, archived?: string, only?: string, before?: string) {
    const found = FOLDERS.find((f) => f[0] === id);
    if (!found) throw missing();
    const [, name, , parts] = found;
    const sections = parts.length
      ? parts.map(
          ([part, label, form, folded]) => [`${id}/${part}`, label, form, !!folded] as const,
        )
      : [[id, name, 'mail', false] as const];
    return {
      id,
      name,
      about: `What belongs in ${name}`,
      sections: sections
        .filter(([section]) => !only || section === only)
        .map(([section, label, form, folded]) => {
          // What is archived is settled: it is shown only on asking, except where all stays.
          const hides = ['mail', 'offer', 'code'].includes(form);
          const all = within(section);
          const settled = hides ? all.filter((t) => !t.inInbox) : [];
          const there = items(archived === section ? all : all.filter((t) => !settled.includes(t)));
          const from = only ? Number(before ?? 0) : 0;
          const to = from + (options.sectionPage ?? 100);
          return {
            id: section,
            name: label,
            about: '',
            form,
            folded,
            items: there.slice(from, to),
            more: Math.max(0, there.length - to),
            next: there.length > to ? String(to) : null,
            archived: items(settled).length,
          };
        }),
    };
  }

  function inbox() {
    const all = mailbox.status.state === 'disconnected' ? [] : held();
    const needs = items(all.filter((t) => t.inInbox || failed(t))).filter(
      (i) => i.need || i.unsent,
    );
    const yet = options.unreadYet?.ids ?? [];
    const not = options.unsortedYet?.ids ?? [];
    const unsure = loose('unsure').filter((i) => !needs.some((n) => n.id === i.id));
    const shown = unsure.slice(0, options.cap ?? 200);
    return {
      needs,
      unsure: shown,
      more: unsure.length - shown.length,
      waiting: options.unreadYet?.waiting ?? 0,
      unreadYet: items(all.filter((t) => yet.includes(t.id))),
      unsorted: options.unsortedYet?.unsorted ?? 0,
      unsortedYet: items(all.filter((t) => not.includes(t.id))),
      hidden: options.hidden?.length ?? 0,
    };
  }

  /** What is in the inbox and lies in no folder. */
  function loose(place: 'unsure' | 'waiting' | 'unsorted') {
    const yet = options.unreadYet?.ids ?? [];
    const not = options.unsortedYet?.ids ?? [];
    return items(
      held().filter(
        (t) =>
          t.inInbox &&
          !placeOf(t) &&
          (place === 'waiting'
            ? yet.includes(t.id)
            : place === 'unsorted'
              ? not.includes(t.id)
              : !yet.includes(t.id) && !not.includes(t.id)),
      ),
    );
  }

  function list(input: Record<string, string>): MailList {
    const place = input.place ?? 'all';
    const shown =
      mailbox.status.state === 'disconnected'
        ? []
        : held().filter((t) =>
            place === 'unread'
              ? t.unread
              : place === 'starred'
                ? starred.has(t.id)
                : place === 'sent'
                  ? t.messages.some((m) => m.mine)
                  : true,
          );
    const at = Number(input.before ?? 0);
    const size = options.page ?? 50;
    if (place === 'unsure' || place === 'waiting' || place === 'unsorted') {
      const all = loose(place);
      return {
        mailbox,
        unread: 0,
        rows: [],
        items: all.slice(at, at + size),
        next: all.length > at + size ? String(at + size) : null,
      };
    }
    return {
      mailbox,
      unread: threads.filter((t) => t.inInbox && t.unread).length,
      rows: [],
      items: items(shown.slice(at, at + size)),
      next: shown.length > at + size ? String(at + size) : null,
    };
  }

  function search(text: string) {
    const words = text.toLowerCase().split(/\s+/).filter(Boolean);
    const found = held().filter((t) => {
      const r = recordOf(t);
      const hay = [
        t.subject,
        r?.headline,
        r?.summary,
        ...(r?.said ?? []).map((x) => x.text),
        ...t.messages.map((m) => `${m.from.name} ${m.text}`),
      ]
        .join(' ')
        .toLowerCase();
      return words.length > 0 && words.every((w) => hay.includes(w));
    });
    return { items: items(found), more: 0 };
  }

  /** A conversation, or all of a thing's, with what was read of it. */
  function conversation(id: string): MailConversation {
    const of = threads.filter(
      (t) => !trashed.has(t.id) && (t.id === id || recordOf(t)?.thing?.id === id),
    );
    const t = of.at(-1);
    if (!t) throw missing();
    const r = recordOf(t);
    if (!r) return t;
    const record: MailRecord = {
      headline: r.headline ?? t.subject,
      detail: r.detail ?? '',
      summary: r.summary ?? '',
      facts: r.facts ?? [],
      who: r.who ?? nameIn(t),
      sender: t.messages[0]!.from.address,
      need: r.need ?? null,
      state: r.state ?? '',
      place: r.section ?? null,
      how: 'ai',
      done: !!r.done,
      dropped: !!r.dropped,
      reason: r.reason ?? '',
      ignored: false,
      said: r.said ?? [],
      asking: { state: 'idle' },
      offerIgnore: r.offerIgnore ?? null,
      keptFromAi: !!r.keptFromAi,
      unreadable: !!r.unreadable,
      application: null,
      questions: r.questions ?? [],
    };
    return {
      ...t,
      id,
      messages: of.flatMap((x) => x.messages),
      record,
      thing: r.thing ? { ...r.thing, conversations: of.map((x) => x.id) } : null,
    };
  }

  const move = (t: MailConversation, inInbox: boolean, message: string) => {
    const was = t.inInbox;
    const waited = done.has(t.id);
    t.inInbox = inInbox;
    if (!inInbox) done.add(t.id);
    return {
      message,
      token: t.id,
      undo: () => {
        t.inInbox = was;
        if (!waited) done.delete(t.id);
      },
    };
  };
  const quiet = (message = '') => ({ message, token: '', undo: null });

  /** The conversations these ids name, a thing's among them. */
  const named = (ids: string[]) =>
    ids.flatMap((id) => {
      const of = threads.filter((t) => t.id === id || recordOf(t)?.thing?.id === id);
      return of.length ? of : [find(id)];
    });
  /** One change to several, taken back as one. */
  function each(ids: string[], message: string, change: (t: MailConversation) => () => void) {
    const undos = named(ids).map(change);
    return {
      message,
      token: ids.join(),
      undo: () => {
        for (const undo of undos.reverse()) undo();
      },
    };
  }
  const settled = (t: MailConversation, patch: FakeRecord) => {
    const was = records[t.id];
    records[t.id] = { ...was, ...patch };
    const left = move(t, false, '').undo;
    return () => {
      if (was) records[t.id] = was;
      else delete records[t.id];
      left();
    };
  };
  const set = (from: Set<string>, id: string, on: boolean) => {
    const was = from.has(id);
    const put = (there: boolean) => (there ? from.add(id) : from.delete(id));
    put(on);
    return () => void put(was);
  };

  // biome-ignore lint/suspicious/noExplicitAny: each action has its own input.
  function act(name: string, input: any) {
    const ids: string[] = input?.ids ?? (input?.id ? [input.id] : []);
    const who = () => (ids.length === 1 ? nameIn(named(ids)[0]!) : `${ids.length}`);
    switch (name) {
      case 'opened':
        find(input.id!).unread = false;
        return quiet();
      case 'archive':
        return each(ids, `Archived ${who()}.`, (t) => move(t, false, '').undo);
      case 'to_inbox':
        return each(ids, 'Moved to the inbox.', (t) => move(t, true, '').undo);
      case 'done':
        return each(ids, 'Done.', (t) => settled(t, { done: true }));
      case 'drop':
        return each(ids, 'Not doing it.', (t) =>
          settled(t, { dropped: true, reason: input.reason }),
        );
      case 'reopen':
        return each(ids, 'Put back.', (t) => {
          const was = records[t.id];
          records[t.id] = { ...was, done: false, dropped: false };
          return () => {
            records[t.id] = was!;
          };
        });
      case 'trash':
        return each(ids, 'Trashed.', (t) => set(trashed, t.id, true));
      case 'restore':
        return each(ids, 'Restored.', (t) => set(trashed, t.id, false));
      case 'star':
        return each(ids, input.on ? 'Starred.' : 'Star removed.', (t) =>
          set(starred, t.id, input.on),
        );
      case 'unread':
        return each(ids, input.on ? 'Marked unread.' : 'Marked read.', (t) => {
          const was = t.unread;
          t.unread = input.on;
          return () => {
            t.unread = was;
          };
        });
      case 'move':
        return each(ids, 'Moved.', (t) => {
          const was = records[t.id];
          records[t.id] = { ...was, section: input.section };
          return () => {
            if (was) records[t.id] = was;
            else delete records[t.id];
          };
        });
      case 'say': {
        const t = find(input.id);
        const was = records[t.id];
        records[t.id] = {
          ...was,
          said: [...(was?.said ?? []), { who: 'you', text: input.text }],
        };
        return quiet('Noted.');
      }
      case 'ignore':
        return quiet(`Ignoring ${input.company}.`);
      case 'reply': {
        const t = find(input.id!);
        const sent = mailMessage({
          id: `local-${++count}`,
          from: person('Sam Quill', ME),
          to: input.all ? t.replyAll : t.replyTo,
          mine: true,
          text: input.text!,
          delivery: { state: 'waiting' },
        });
        t.messages.push(sent);
        if (input.written !== null && t.written) {
          used.set(sent.id, t.written);
          t.written = null;
        }
        done.add(t.id);
        return { message: `Sending to ${nameIn(t)}.`, token: `send:${sent.id}`, undo: null };
      }
      case 'send': {
        if (!/@/.test(input.to!)) throw invalid('Enter a full email address.');
        const id = `local-${++count}`;
        const to = (input.to as string).split(',').map((a) => person('', a.trim()));
        const sent = mailMessage({
          id,
          from: person('Sam Quill', ME),
          to,
          mine: true,
          text: input.body!,
          delivery: { state: 'waiting' },
        });
        const thread = { ...mailThread(id, 'Sam Quill', input.subject!), messages: [sent] };
        threads.unshift({ ...thread, unread: false, inInbox: false, replyTo: to, replyAll: to });
        done.add(id);
        return { message: `Sending to ${input.to}.`, token: `send:${id}`, undo: null };
      }
      case 'send_again':
        holding(input.id!).message.delivery = { state: 'sending' };
        return quiet('Sending.');
      case 'discard_unsent': {
        const { thread } = holding(input.id!);
        thread.messages = thread.messages.filter((m) => m.id !== input.id);
        if (!thread.messages.length) threads.splice(threads.indexOf(thread), 1);
        return quiet('Discarded.');
      }
      case 'write_reply':
        find(input.id!).writing = { state: 'busy' };
        return quiet(`Writing a reply to ${nameIn(find(input.id!))}.`);
      case 'stop_writing':
        find(input.id!).writing = { state: 'ready' };
        return quiet('Stopped writing.');
      case 'file_get':
        fileOf(input).state = { state: 'here' };
        return quiet();
      case 'file_save': {
        const file = fileOf(input);
        file.state = { state: 'saved', name: file.name };
        return quiet(`Saved ${file.name}.`);
      }
      case 'check_now':
        return quiet();
      case 'connect':
        if (!input.client!.includes('installed'))
          throw invalid('That is a web client. Create a Desktop app client in the same project.');
        mailbox.status = { state: 'connecting' };
        return quiet();
      case 'connect_cancel':
        mailbox.status = { state: 'disconnected', reason: null };
        return quiet();
      case 'disconnect':
        mailbox.status = { state: 'disconnected', reason: null };
        mailbox.address = null;
        return quiet('Disconnected.');
      default:
        throw { code: 'not_found', message: `No action ${name}.`, details: null };
    }
  }

  return {
    mailbox,
    threads,
    thread: find,
    act,
    /** Undo of a send keeps the mail, held. */
    takeBack(token: string) {
      const { thread, message } = holding(token.slice('send:'.length));
      if (message.delivery.state !== 'waiting')
        throw { code: 'not_found', message: 'That has already been sent.', details: null };
      message.delivery = { state: 'held' };
      thread.written = used.get(message.id) ?? thread.written;
      done.delete(thread.id);
    },
    records,
    starred,
    query(name: string, input: Record<string, string>): unknown {
      if (name === 'conversation') return conversation(input.id!);
      if (name === 'overview') return overview();
      if (name === 'inbox') return inbox();
      if (name === 'folder') return folder(input.id!, input.archived, input.section, input.before);
      if (name === 'search') return search(input.text!);
      if (name === 'icon') return { picture: null };
      if (name === 'file_part') {
        const bytes = options.bytes ?? 'Invented file';
        const offset = Number(input.offset);
        const end = offset + (options.part ?? 1_000_000);
        return {
          data: btoa(bytes.slice(offset, end)),
          next: end < bytes.length ? end : null,
        };
      }
      if (name === 'list') return list(input);
      throw { code: 'not_found', message: `No query ${name}.`, details: null };
    },
    waiting: () =>
      threads
        .filter((t) => !done.has(t.id))
        .map((t) => ({
          id: t.id,
          who: nameIn(t),
          subject: t.subject,
          failed: t.messages.some((m) => m.delivery.state === 'failed'),
        })),
    wrote(id: string, text: string, tone: MailTone) {
      const t = find(id);
      t.written = { number: (t.written?.number ?? 0) + 1, tone, text };
      t.writing = { state: 'ready' };
    },
    writing(id: string, writing: MailWriting) {
      find(id).writing = writing;
    },
  };
}
