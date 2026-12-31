import { openLink } from '../../lib/client/open-link';
import {
  type Action,
  defineModule,
  type ItemContext,
  type ItemRead,
  type ItemView,
  type ListContext,
  type ListView,
} from '../../lib/modules/types';
import { SETTING } from '../../shell/setting-names';
import {
  acts,
  allItems,
  type Conversation,
  conversation,
  load,
  type MailData,
  NOTHING,
} from './adapter';
import Compose from './Compose.svelte';
import ConversationBody from './Conversation.svelte';
import { NEW, spent, undone } from './edit';
import MailSettings from './MailSettings.svelte';
import { replyTo } from './reply';
import Screen from './Screen.svelte';
import { standing } from './states';
import { CONTRACT } from './types';
import Waiting from './Waiting.svelte';
import { mailWhen, nameOf } from './words';

const EXAMPLES: Record<string, string> = {
  brief: 'Hi Alex,\n\nTuesday at 14:00 works.',
  neutral: 'Hi Alex,\n\nThank you, I would be glad to talk. Tuesday at 14:00 works well for me.',
  warm: 'Hi Alex,\n\nThank you so much, that is lovely to hear. I would be very glad to talk, and Tuesday at 14:00 works well for me.',
};

function list(data: MailData, _filter: string, context?: ListContext): ListView {
  const { notice } = standing(data, context?.onEngine ?? true);
  return {
    count: '',
    sections: [],
    empty: { title: '', text: '' },
    ...(notice ? { notice } : {}),
    more: data.next !== null,
  };
}

/** Why nothing can be sent, if it cannot. */
function unable(data: MailData): string {
  const state = data.mailbox?.status.state;
  if (state === 'disconnected') return 'Connect a Google account before writing mail.';
  return state === 'signed_out' ? 'Sign in to Google again before sending mail.' : '';
}

function compose(data: MailData, { drafts }: ItemContext): ItemView {
  const keys = ['to', 'subject', 'body'].map((k) => `mail:${NEW}:${k}`);
  const read = (i: number) => drafts.get(keys[i]!) ?? '';
  const why = unable(data);
  const send: Action = {
    label: 'Send',
    style: 'primary',
    main: true,
    deliberate: true,
    errorField: 'c-to',
    undone: (after) => undone(after),
    spent: (query, token) => spent(query, token),
    check: () => {
      if (!read(0).trim()) return { field: 'c-to', message: 'Say who it is for.' };
      if (!read(2).trim()) return { field: 'c-body', message: 'The message is empty.' };
      return null;
    },
    act: () => acts.send(read(0), read(1), read(2)),
  };
  const address = data.mailbox?.address;
  return {
    title: 'Write a mail',
    meta: '',
    name: 'the new mail',
    body: { component: Compose, props: { unable: why } },
    drafts: keys,
    note: !why && address ? `Sends from ${address}.` : '',
    hints: why ? [] : ['⌘↵ send'],
    actions: why
      ? [{ label: 'Close', main: true, close: true }]
      : [send, { label: 'Cancel', close: true }],
  };
}

function thread(data: MailData, id: string, context: ItemContext): ItemView {
  const { drafts } = context;
  const read = (context.read ?? { state: 'loading' }) as ItemRead<Conversation>;
  const c = read.value;
  const summary = allItems(data).find((i) => i.id === id);
  const last = c?.messages.at(-1);
  const other = c?.messages.filter((m) => !m.mine).at(-1);
  const name = (other ? nameOf(other.from) : summary?.who) ?? 'this mail';
  const who = last ? (last.mine ? 'You' : nameOf(last.from)) : summary?.who;
  const at = last?.at ?? summary?.at;

  // Nothing here has gone: it can only be sent, edited or discarded.
  const unsent = c
    ? !c.messages.some((m) => m.delivery.state === 'sent')
    : !!summary?.unsent && summary.count === 1;
  const inInbox = c?.inInbox;
  const away: Action | null =
    inInbox === undefined || unsent
      ? null
      : inInbox
        ? { label: 'Archive', act: () => acts.archive(id) }
        : { label: 'Move to inbox', stays: true, act: () => acts.toInbox(id) };

  const address = data.mailbox?.address ?? '';
  const signedOut = data.mailbox?.status.state === 'signed_out';
  const can = !!c && !unsent && !signedOut && c.replyTo.length > 0;
  const replying = `mail:replying:${id}`;
  const usual = context.setting('tone');
  const show =
    can && (!!c.written || c.writing.state === 'busy' || drafts.get(replying) !== undefined);
  const state = () => replyTo(c!, (key) => drafts.get(key), usual);
  const field = `reply-${id}`;

  const send: Action = {
    label: 'Send reply',
    style: 'primary',
    main: true,
    deliberate: true,
    stays: true,
    spends: true,
    undone: (after) => undone(after, id),
    spent: (query, token) => spent(query, token, id),
    check: () => (state().text.trim() ? null : { field, message: 'Write a reply before sending.' }),
    errorField: field,
    act: () => {
      const { text, all, byAi, to, number } = state();
      const shown = to.map((p) => p.address);
      return acts.reply(id, text, all, byAi ? Number(number) : null, shown);
    },
  };
  const reply: Action = {
    label: 'Reply',
    style: 'primary',
    main: true,
    run: () => drafts.set(replying, 'yes'),
    focus: field,
  };
  const gmail: Action | null =
    c?.gmailUrl && !unsent ? { label: 'Open in Gmail', run: () => openLink(c.gmailUrl) } : null;

  const actions = [...(can ? [show ? send : reply] : []), ...(away ? [away] : [])];
  // Nothing to do to what is not there.
  if (read.state === 'missing') actions.splice(0, actions.length, { label: 'Close', close: true });

  return {
    title: c ? c.subject || '(no subject)' : summary?.headline || 'Mail',
    meta: who && at ? `${who} · ${mailWhen(at)}` : '',
    name,
    body: {
      component: ConversationBody,
      props: { read, own: address, reply: show, usual },
    },
    actions,
    keys: away ? { e: away } : {},
    drafts: c ? [replying, ...state().keys] : [],
    note: signedOut
      ? 'Sign in to Google again to send.'
      : show && address
        ? `Sends from ${address}.`
        : '',
    commands: [
      ...(can ? [{ label: 'Reply', icon: 'reply' as const, action: reply }] : []),
      ...(away ? [{ label: away.label, icon: 'archive' as const, key: 'E', action: away }] : []),
      ...(gmail ? [{ label: 'Open in Gmail', icon: 'mail' as const, action: gmail }] : []),
    ],
  };
}

export const mail = defineModule<MailData>({
  id: 'mail',
  contract: CONTRACT,
  icon: 'mail',
  tint: 'mail',
  shortcuts: [
    ['Archive mail', 'E'],
    ['Trash mail', '#'],
    ['Star mail', 'S'],
    ['Reply to a mail', 'R'],
    ['Move mail to a folder', 'V'],
    ['Pick a mail', 'X'],
    ['Open the selected mail', '↵'],
    ['Search mail', '/'],
    ['Write a mail', 'C'],
  ],
  miniLabel: (figure) => `${figure.unit} mail`,
  settingExample: (key, value) => (key === 'tone' ? (EXAMPLES[value('tone')] ?? null) : null),
  emptyData: NOTHING,
  // Not where the screen was: only words.
  keeps: (key) => key.startsWith('mail:') && key !== 'mail:screen',
  screen: Screen,
  fills: true,
  waiting: Waiting,
  show: (id, main) => ({ open: id, reply: main }),
  queried: true,
  settings: MailSettings,
  subpages: { google: SETTING.google, folders: 'Folders', reading: 'Reading mail' },
  settingsRows: [
    { name: SETTING.google, subpage: 'google' },
    { name: 'Folders', subpage: 'folders' },
    { name: 'Reading mail', subpage: 'reading' },
  ],
  load,
  open: conversation,
  shown: acts.opened,
  // Events say when these change; asking again covers a browser that has none.
  arriving: (value) => {
    const { messages, writing, record } = value as Conversation;
    return (
      writing.state === 'busy' ||
      record?.asking.state === 'busy' ||
      messages.some(
        (m) =>
          m.images === 'loading' ||
          m.delivery.state === 'waiting' ||
          m.delivery.state === 'sending' ||
          m.files.some((f) => f.state.state === 'fetching'),
      )
    );
  },
  list,
  item: (data, id, context) => (id === NEW ? compose(data, context) : thread(data, id, context)),
  entries: (data) =>
    allItems(data).map((m) => ({ id: m.id, label: m.headline, hint: m.who, section: 'Mail' })),
  newItems: [{ id: NEW, label: 'Write a mail', short: 'Write' }],
});
