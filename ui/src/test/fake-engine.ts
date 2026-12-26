/** An in-memory engine behind the same `call` API, with invented data. */
import type { CoreSettings, EngineInfo, HomeView, ModuleInfo } from '../lib/client/bindings';
import type { Transport } from '../lib/client/transport';
import type { Message } from '../modules/mail/adapter';

type Params = Record<string, never> & {
  id: string;
  enabled: boolean;
  patch: Partial<CoreSettings>;
  module: string;
  name: string;
  input: Record<string, string>;
  undo: { module: string; token: string };
};

const message = (id: string, from: string, subject: string, draft: string | null): Message => ({
  id,
  from,
  org: '',
  subject,
  at: '09:00',
  to: 'sam@example.com',
  unread: true,
  replied: false,
  archived: false,
  body: [`Hello, this is ${from}.`],
  draft: draft ? { tone: 'neutral', brief: draft, neutral: draft, warm: draft } : null,
  needsReply: true,
});

const module = (id: string, name: string): ModuleInfo => ({
  id,
  name,
  description: `${name} module`,
  prerequisites: [],
  status: { state: 'on' },
  settings: [],
});

export type FakeOptions = {
  modules?: ('mail' | 'money')[];
  engine?: Partial<EngineInfo>;
  settings?: Partial<CoreSettings>;
  /** Modules that failed to start, with why; `retry` is what starting them again reports. */
  failed?: { id: 'mail' | 'money'; reason: string; retry: string };
  /** Offer the first mail under Home's new mail. */
  fresh?: boolean;
  /** Put a date under Home's coming up and a payment, with Undo, under its activity. */
  past?: boolean;
  /** The waiting rows' button label. */
  action?: string;
};

export function fakeEngine(options: FakeOptions = {}) {
  const ids = options.modules ?? ['mail', 'money'];
  const names = { mail: 'Mail', money: 'Transactions' };
  const calls: { method: string; params: unknown }[] = [];
  let settings: CoreSettings = {
    theme: 'light',
    scene: 'day',
    sidebarWidth: 232,
    sidebarCollapsed: false,
    figuresCollapsed: false,
    figuresOrder: [],
    figuresHidden: [],
    menuBarIcon: false,
    openAtLogin: false,
    ...options.settings,
  };
  const modules = ids.map((id) => module(id, names[id]));
  const { failed } = options;
  if (failed)
    modules.find((m) => m.id === failed.id)!.status = { state: 'failed', reason: failed.reason };
  const mailInfo = modules.find((m) => m.id === 'mail');
  if (mailInfo) {
    mailInfo.settings = [
      {
        key: 'signature',
        label: 'Signature',
        help: null,
        group: null,
        control: { type: 'text', default: 'Sam', multiline: false, placeholder: null },
      },
    ];
  }
  const moneyInfo = modules.find((m) => m.id === 'money');
  if (moneyInfo) {
    moneyInfo.settings = [
      {
        key: 'limit',
        label: 'Monthly limit',
        help: null,
        group: null,
        control: { type: 'text', default: '1800', multiline: false, placeholder: null },
      },
    ];
  }
  mailInfo?.settings.push({
    key: 'tone',
    label: 'Writing tone',
    help: null,
    group: null,
    control: {
      type: 'choice',
      default: 'neutral',
      options: [
        { value: 'brief', label: 'Brief' },
        { value: 'neutral', label: 'Neutral' },
        { value: 'warm', label: 'Warm' },
      ],
    },
  });
  const stored: Record<string, string> = {};
  /** Calls waiting to be let through, by method. */
  const gates: { method: string; open: Promise<void> }[] = [];
  const messages = [
    message('m1', 'Ada Vale', 'Lunch on Friday?', null),
    message('m2', 'Ben Orr', 'Draft contract', null),
    message('m3', 'Cleo Park', 'Walk on Sunday', null),
  ];
  const gone = new Set<string>();
  const history: (() => void)[] = [];
  const on = (id: string) => modules.some((m) => m.id === id && m.status.state === 'on');

  function home(): HomeView {
    return {
      now: { date: '2026-12-26', time: '10:20' },
      waiting: on('mail')
        ? messages
            .filter((m) => m.needsReply && !gone.has(m.id))
            .map((m) => ({
              item: { module: 'mail', id: m.id },
              title: `Reply to ${m.from}`,
              subtitle: m.subject,
              since: '1 h',
              action: options.action ?? 'Reply',
              quickAct: null,
            }))
        : [],
      figures: modules
        .filter((m) => m.status.state === 'on')
        .map((m) => ({
          module: m.id,
          figure: {
            value: '3',
            unit: m.id === 'mail' ? 'unread' : 'things',
            detail: null,
            bar: null,
            link: null,
          },
        })),
      fresh:
        options.fresh && on('mail')
          ? [
              {
                module: 'mail',
                heading: 'New mail',
                rows: [
                  {
                    item: { module: 'mail', id: 'm2' },
                    title: 'Ben Orr',
                    subtitle: 'Draft contract',
                    when: '09:00',
                  },
                ],
              },
            ]
          : [],
      comingUp: options.past ? [{ date: '2026-12-29', title: 'Rent is due', item: null }] : [],
      activity: options.past
        ? [
            {
              when: 'Today',
              title: 'Corner Market',
              detail: 'Groceries',
              item: null,
              undo: { module: 'money', token: 'u1' },
            },
          ]
        : [],
    };
  }

  function answer(method: string, p: Params): unknown {
    switch (method) {
      case 'engine_info':
        return {
          version: '0.1.0',
          sandbox: false,
          deviceName: 'This Mac',
          platform: 'macos',
          status: { state: 'ready' },
          dataFolder: '/data/talaria',
          notice: null,
          ...options.engine,
        } satisfies EngineInfo;
      case 'modules_list':
        return modules;
      case 'module_set_enabled': {
        const found = modules.find((m) => m.id === p.id)!;
        found.status =
          p.enabled && failed?.id === p.id
            ? { state: 'failed', reason: failed.retry }
            : { state: p.enabled ? 'on' : 'off' };
        return structuredClone(modules);
      }
      case 'settings_get':
        return settings;
      case 'settings_set':
        settings = { ...settings, ...p.patch };
        return settings;
      case 'home':
        return home();
      case 'module_query':
        if (p.module === 'mail') {
          if (p.name === 'read') return messages.find((m) => m.id === p.input.id);
          const mails = messages.filter((m) => !gone.has(m.id));
          return { unread: mails.length, account: 'sam@example.com', mails };
        }
        return { month: 'December', limit: 100, spent: 0, categories: [], payments: [] };
      case 'module_settings_get':
      case 'module_setting_set': {
        const q = p as unknown as { key?: string; value?: string };
        if (q.key === 'limit' && !(Number(q.value) > 0)) {
          throw { code: 'validation', message: 'Enter a limit above zero.', details: null };
        }
        if (q.key) stored[q.key] = q.value!;
        return { signature: 'Sam', ...stored };
      }
      case 'module_data_remove':
        return { message: 'Data removed.', undo: null };
      case 'module_act': {
        const { id } = p.input;
        if (p.name === 'send') {
          if (!/@/.test(p.input.to!)) {
            throw { code: 'validation', message: 'Enter a full email address.', details: null };
          }
          return { message: `Mail to ${p.input.to} sent.`, undo: null };
        }
        const found = messages.find((m) => m.id === id)!;
        gone.add(found.id);
        history.push(() => gone.delete(found.id));
        const verb = p.name === 'reply' ? 'Reply sent to' : 'Archived';
        return { message: `${verb} ${found.from}.`, undo: { module: 'mail', token: found.id } };
      }
      case 'undo':
        history.pop()?.();
        return { message: 'Undone.', undo: null };
      default:
        throw { code: 'not_found', message: `No method ${method}.`, details: null };
    }
  }

  let down = false;
  let changed = () => {};
  const transport: Transport = {
    async send(method, params) {
      calls.push({ method, params });
      if (down) throw new TypeError('Failed to fetch');
      const reply = structuredClone(answer(method, (params ?? {}) as Params));
      const at = gates.findIndex((g) => g.method === method);
      if (at >= 0) await gates.splice(at, 1)[0]!.open;
      return reply;
    },
    subscribe(onChange) {
      changed = onChange;
      return () => {};
    },
  };

  return {
    transport,
    calls,
    get settings() {
      return settings;
    },
    /** Hold the answer to the next `method` call until the returned function is called. */
    hold(method: string) {
      let release = () => {};
      gates.push({
        method,
        open: new Promise<void>((resolve) => {
          release = resolve;
        }),
      });
      return () => release();
    },
    /** Answer again. */
    recover() {
      down = false;
    },
    /** Signal that something changed, as the engine does. */
    changed: () => changed(),
    /** Stop answering without saying so. */
    drop() {
      down = true;
    },
    /** Make the engine stop answering, then signal a refresh. */
    stop() {
      down = true;
      changed();
    },
  };
}
