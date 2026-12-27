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
import { whenSeen } from '../../shell/dates';
import { SETTING } from '../../shell/setting-names';
import { acts, type Conversation, conversation, FILTERS, load, type MailData } from './adapter';
import Compose from './Compose.svelte';
import ConversationBody from './Conversation.svelte';
import { NEW, spent, undone } from './edit';
import MailSettings from './MailSettings.svelte';
import { replyTo } from './reply';
import { CONTRACT, type MailRow } from './types';
import { mailWhen, nameOf } from './words';

const EXAMPLES: Record<string, string> = {
  brief: 'Hi Alex,\n\nTuesday at 14:00 works.',
  neutral: 'Hi Alex,\n\nThank you, I would be glad to talk. Tuesday at 14:00 works well for me.',
  warm: 'Hi Alex,\n\nThank you so much, that is lovely to hear. I would be very glad to talk, and Tuesday at 14:00 works well for me.',
};

const row = (m: MailRow) => ({
  id: m.id,
  title: m.count > 1 ? `${m.who} (${m.count})` : m.who,
  sub: m.subject || '(no subject)',
  snippet: m.snippet,
  meta: mailWhen(m.at),
  unread: m.unread,
  dot: true,
  files: m.files,
  ...(m.unsent ? { flag: 'Not sent' } : {}),
});

function list(data: MailData, chosen: string, context?: ListContext): ListView {
  const onEngine = context?.onEngine ?? true;
  const filters = Object.keys(FILTERS);
  const box = data.mailbox;
  const state = box?.status.state;
  const view: ListView = {
    count: !box || state === 'disconnected' ? '' : `${data.unread} unread`,
    filters,
    sections: [],
    empty: { title: 'Your inbox is empty', text: 'New mail appears here.' },
  };
  const connect = { label: 'Connect Google account', settings: 'google' };

  if (box?.status.state === 'disconnected' && box.status.reason) {
    view.notice = { text: box.status.reason, alert: true };
  }
  if (state === 'disconnected') {
    view.empty = onEngine
      ? {
          title: 'No Google account',
          text: 'Connect your Google account to read and send mail here.',
          action: connect,
        }
      : { title: 'No Google account', text: 'Connect it on your Mac to read mail here.' };
    return view;
  }
  if (!box || data.filter !== (FILTERS[chosen] ?? 'inbox')) {
    view.loading = 'Reading your mail';
    return view;
  }

  view.sections = [{ label: chosen || 'Inbox', rows: data.rows.map(row) }];
  view.more = data.next !== null;
  const status = box.status;
  if (status.state === 'connecting') {
    view.empty = {
      title: 'Connecting',
      text: onEngine
        ? 'Finish signing in to Google in your browser.'
        : 'Your Mac is signing in to Google.',
    };
  } else if (status.state === 'loading') {
    const have = `${status.have} ${status.have === 1 ? 'conversation' : 'conversations'} so far.`;
    const again = { label: 'Try again', act: acts.checkNow() };
    if (status.reason) {
      view.notice = { text: `${status.reason} ${have}`, action: again, alert: true };
      view.empty = { title: 'Your mail could not be fetched yet', text: status.reason };
    } else {
      view.notice = { text: `Getting the last 30 days of mail. ${have}` };
      view.empty = { title: 'Getting your mail', text: have };
    }
  } else if (status.state === 'behind') {
    const since = box.checkedAt ? ` Last checked ${whenSeen(box.checkedAt)}.` : '';
    // Never fetched: there is no telling whether the inbox is empty.
    const never = !box.checkedAt && !data.rows.length;
    view.notice = {
      text: `${status.reason}${since}`,
      action: { label: never ? 'Try again' : 'Check now', act: acts.checkNow() },
    };
    if (never) view.empty = { title: 'Your mail could not be fetched yet', text: status.reason };
  } else if (status.state === 'signed_out') {
    view.notice = onEngine
      ? { text: status.reason, action: { label: 'Sign in again', settings: 'google' } }
      : { text: `${status.reason} Sign in again on your Mac.` };
  }
  const unfetched = status.state === 'loading' || (status.state === 'behind' && !box.checkedAt);
  if (!unfetched && !data.rows.length && data.filter === 'unread') {
    view.empty = {
      title: 'Nothing unread',
      text: 'You have read everything in your inbox.',
      action: { label: 'Show the inbox', filter: 'Inbox' },
    };
  } else if (!unfetched && !data.rows.length && data.filter === 'all') {
    view.empty = { title: 'No mail', text: 'Nothing has arrived or been sent in 30 days.' };
  }
  return view;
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
  const { drafts, wantsMain } = context;
  const read = (context.read ?? { state: 'loading' }) as ItemRead<Conversation>;
  const c = read.value;
  const summary = data.rows.find((r) => r.id === id);
  const last = c?.messages.at(-1);
  const other = c?.messages.filter((m) => !m.mine).at(-1);
  const name = (other ? nameOf(other.from) : summary?.who) ?? 'this mail';
  const who = last ? (last.mine ? 'You' : nameOf(last.from)) : summary?.who;
  const at = last?.at ?? summary?.at;

  // Nothing here has gone: it can only be sent, edited or discarded.
  const unsent = c
    ? !c.messages.some((m) => m.delivery.state === 'sent')
    : !!summary?.unsent && summary.count === 1;
  const failed = !!c?.messages.some((m) => m.delivery.state === 'failed');
  const inInbox = c?.inInbox ?? summary?.inInbox;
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
    can &&
    // Opened from Home to see what did not go, not to write.
    ((wantsMain && !failed) ||
      !!c.written ||
      c.writing.state === 'busy' ||
      drafts.get(replying) !== undefined);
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
      const { text, all, byAi, to } = state();
      const shown = to.map((p) => p.address);
      return acts.reply(id, text, all, byAi ? c!.written!.number : null, shown);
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
    title: c ? c.subject || '(no subject)' : summary?.subject || 'Mail',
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
    hints: [
      ...(can ? [show ? '⌘↵ send' : '↵ reply'] : []),
      ...(away ? [`E ${away.label.toLowerCase()}`] : []),
    ],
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
  shortcuts: [['Archive mail', 'E']],
  miniLabel: (figure) => `${figure.unit} mail`,
  settingExample: (key, value) => (key === 'tone' ? (EXAMPLES[value('tone')] ?? null) : null),
  emptyData: { filter: 'inbox', mailbox: null, unread: 0, rows: [], next: null },
  queried: true,
  settings: MailSettings,
  subpages: { google: SETTING.google },
  settingsRows: [{ name: SETTING.google, subpage: 'google' }],
  load,
  open: conversation,
  shown: acts.opened,
  // Events say when these change; asking again covers a browser that has none.
  arriving: (value) =>
    (value as Conversation).messages.some(
      (m) =>
        m.images === 'loading' ||
        m.delivery.state === 'waiting' ||
        m.delivery.state === 'sending' ||
        m.files.some((f) => f.state.state === 'fetching'),
    ),
  list,
  item: (data, id, context) => (id === NEW ? compose(data, context) : thread(data, id, context)),
  entries: (data) =>
    data.rows.map((m) => ({ id: m.id, label: m.subject, hint: m.who, section: 'Mail' })),
  newItems: [{ id: NEW, label: 'Write a mail', short: 'Write' }],
});
