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
              action: 'Reply',
              quickAct: null,
            }))
        : [],
      figures: modules
        .filter((m) => m.status.state === 'on')
        .map((m) => ({
          module: m.id,
          figure: { value: '3', unit: 'things', detail: null, bar: null, link: null },
        })),
      fresh: [],
      comingUp: [],
      activity: [],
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
        found.status = { state: p.enabled ? 'on' : 'off' };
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
      case 'module_act': {
        const { id } = p.input;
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
      return structuredClone(answer(method, (params ?? {}) as Params));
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
    /** Make the engine stop answering, then signal a refresh. */
    stop() {
      down = true;
      changed();
    },
  };
}
