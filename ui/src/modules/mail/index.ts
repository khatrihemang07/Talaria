import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemView,
} from '../../lib/modules/types';
import { acts, load, type MailData, type Message, type Tone } from './adapter';
import Compose from './Compose.svelte';
import MessageBody from './MessageBody.svelte';
import { CONTRACT } from './types';

const NEW = 'new:mail';
const EXAMPLES: Record<string, string> = {
  brief: 'Hi Priya,\n\nTuesday at 14:00 works.',
  neutral: 'Hi Priya,\n\nThank you, I would be glad to talk. Tuesday at 14:00 works well for me.',
  warm: 'Hi Priya,\n\nThank you so much, that is lovely to hear. I would be very glad to talk, and Tuesday at 14:00 works well for me.',
};

/** The tone a mail is answered in until another is chosen: the one AI wrote in, if it did. */
export const toneOf = (m: Message, chosen: string | undefined): Tone =>
  (chosen as Tone | undefined) ??
  (m.writing.state === 'done' ? m.writing.tone : (m.draft?.tone ?? 'neutral'));

/** What AI wrote for a mail, if that is what is offered in the chosen tone. */
export const written = (m: Message, tone: string | undefined): string | undefined =>
  m.writing.state === 'done' && (!m.draft || toneOf(m, tone) === m.writing.tone)
    ? m.writing.text
    : undefined;

/** The draft offered for a mail, in the chosen tone. */
export const suggested = (m: Message, tone: string | undefined): string =>
  written(m, tone) ?? m.draft?.[toneOf(m, tone)] ?? '';
const row = (m: Message) => ({
  id: m.id,
  title: m.from,
  sub: m.subject,
  meta: m.at,
  unread: m.unread,
  dot: true,
});

function compose(data: MailData, { drafts }: ItemContext): ItemView {
  const keys = ['to', 'subject', 'body'].map((k) => `mail:${NEW}:${k}`);
  const read = (i: number) => drafts.get(keys[i]!) ?? '';
  return {
    title: 'Write a mail',
    meta: '',
    name: 'the new mail',
    body: { component: Compose, props: {} },
    drafts: keys,
    note: `Sends from ${data.account}.`,
    hints: ['⌘↵ send'],
    actions: [
      {
        label: 'Send',
        style: 'primary',
        main: true,
        errorField: 'c-to',
        check: () => {
          if (!read(0).trim()) return { field: 'c-to', message: 'Say who it is for.' };
          if (!read(2).trim()) return { field: 'c-body', message: 'The message is empty.' };
          return null;
        },
        act: () => acts.send(read(0), read(1), read(2)),
      },
      { label: 'Cancel', close: true },
    ],
  };
}

function message(data: MailData, m: Message, { drafts, wantsMain }: ItemContext): ItemView {
  const key = `mail:${m.id}`;
  const replying = `mail:replying:${m.id}`;
  const show = !m.replied && (wantsMain || !!m.draft || drafts.get(replying) !== undefined);
  const text = () => drafts.get(key) ?? suggested(m, drafts.get(`mail:tone:${m.id}`));
  const field = `reply-${m.id}`;

  const send: Action = {
    label: 'Send reply',
    style: 'primary',
    main: true,
    check: () => {
      if (m.writing.state === 'busy')
        return { field, message: 'Wait for the reply, or stop writing it.' };
      return text().trim() ? null : { field, message: 'Write a reply before sending.' };
    },
    errorField: field,
    act: () => acts.reply(m.id, text()),
  };
  const reply: Action = {
    label: 'Reply',
    style: 'primary',
    main: true,
    run: () => drafts.set(replying, 'yes'),
    focus: field,
  };
  const archive: Action = { label: 'Archive', act: () => acts.archive(m.id) };
  const noReply: Action = {
    label: 'No reply needed',
    style: 'plain',
    act: () => acts.noReply(m.id),
  };
  const done: Action = { label: 'Done', main: true, close: true };

  return {
    title: m.subject,
    meta: [m.from + (m.org ? `, ${m.org}` : ''), m.at, `to ${data.account}`].join(' · '),
    name: m.from,
    body: { component: MessageBody, props: { message: m, show } },
    actions: [show ? send : m.replied ? done : reply, archive, ...(m.needsReply ? [noReply] : [])],
    keys: { e: archive },
    drafts: [key, replying, `mail:tone:${m.id}`, `mail:aside:${m.id}`],
    note: show ? `Sends from ${data.account}.` : '',
    hints: [show ? '⌘↵ send' : '↵ reply', 'E archive'],
    commands: [
      ...(m.replied ? [] : [{ label: 'Reply', icon: 'reply' as const, action: reply }]),
      { label: 'Archive', icon: 'archive', key: 'E', action: archive },
      ...(m.needsReply
        ? [{ label: 'No reply needed', icon: 'check' as const, action: noReply }]
        : []),
    ],
  };
}

export const mail = defineModule<MailData>({
  id: 'mail',
  contract: CONTRACT,
  icon: 'mail',
  tint: 'mail',
  shortcuts: [['Archive mail', 'E']],
  miniLabel: (figure) => `${figure.unit} mail`,
  settingExample: (key, value) =>
    key === 'tone'
      ? `${EXAMPLES[value('tone')] ?? EXAMPLES.neutral}\n\n${value('signature')}`
      : null,
  emptyData: { account: '', messages: [] },
  load,
  list(data, filter) {
    const unread = data.messages.filter((m) => m.unread);
    const only = filter === 'Unread';
    const read = only ? [] : data.messages.filter((m) => !m.unread);
    return {
      count: `${unread.length} unread`,
      filters: ['All', 'Unread'],
      sections: [
        { label: 'Unread', rows: unread.map(row) },
        { label: 'Earlier', heading: 'Earlier', rows: read.map(row) },
      ].filter((s) => s.rows.length),
      empty:
        only && data.messages.length
          ? {
              title: 'Nothing unread',
              text: 'Show all mail to see what you have read.',
              action: { label: 'Show all mail', filter: 'All' },
            }
          : { title: 'Your inbox is empty', text: 'New mail appears here.' },
    };
  },
  item(data, id, context) {
    if (id === NEW) return compose(data, context);
    const m = data.messages.find((x) => x.id === id);
    return m ? message(data, m, context) : null;
  },
  entries: (data) =>
    data.messages.map((m) => ({ id: m.id, label: m.subject, hint: m.from, section: 'Mail' })),
  newItems: [{ id: NEW, label: 'Write a mail' }],
});
