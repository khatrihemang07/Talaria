/** The fake engine's Mail, with invented mail. */
import type {
  Mailbox,
  MailConversation,
  MailFile,
  MailList,
  MailMessage,
  MailPerson,
  MailRow,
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

export type FakeMail = {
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

  const row = (t: MailConversation): MailRow => {
    const last = t.messages.at(-1)!;
    return {
      id: t.id,
      who: nameIn(t),
      subject: t.subject,
      snippet: last.snippet,
      at: last.at,
      unread: t.unread,
      inInbox: t.inInbox,
      count: t.messages.length,
      files: t.messages.some((m) => m.files.length > 0),
      unsent: t.messages.some((m) => ['failed', 'held'].includes(m.delivery.state)),
    };
  };

  function list(input: Record<string, string>): MailList {
    const filter = input.filter ?? 'inbox';
    const shown =
      mailbox.status.state === 'disconnected'
        ? []
        : threads.filter(
            (t) => filter === 'all' || (t.inInbox && (filter !== 'unread' || t.unread)),
          );
    const at = Number(input.before ?? 0);
    const size = options.page ?? 50;
    return {
      mailbox,
      unread: threads.filter((t) => t.inInbox && t.unread).length,
      rows: shown.slice(at, at + size).map(row),
      next: shown.length > at + size ? String(at + size) : null,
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

  function act(name: string, input: Record<string, string>) {
    switch (name) {
      case 'opened':
        find(input.id!).unread = false;
        return quiet();
      case 'archive':
        return move(find(input.id!), false, `Archived ${nameIn(find(input.id!))}.`);
      case 'to_inbox':
        return move(find(input.id!), true, 'Moved to the inbox.');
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
        done.add(t.id);
        return { message: `Sending to ${nameIn(t)}.`, token: `send:${sent.id}`, undo: null };
      }
      case 'send': {
        if (!/@/.test(input.to!)) throw invalid('Enter a full email address.');
        const id = `local-${++count}`;
        const to = input.to!.split(',').map((a) => person('', a.trim()));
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
      done.delete(thread.id);
    },
    query(name: string, input: Record<string, string>): unknown {
      if (name === 'conversation') return find(input.id!);
      if (name === 'file_part') {
        const bytes = options.bytes ?? 'Invented file';
        const offset = Number(input.offset);
        const end = offset + (options.part ?? 1_000_000);
        return {
          data: btoa(bytes.slice(offset, end)),
          next: end < bytes.length ? end : null,
        };
      }
      return list(input);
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
