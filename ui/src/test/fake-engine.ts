/** An in-memory engine behind the same `call` API, with invented data. */
import {
  type ActivityEntry,
  type AiChoice,
  type AiConnection,
  type AiDraft,
  type AiFound,
  type AiRequestRow,
  type AiUsageView,
  type AiView,
  type BrowserAccess,
  CONTRACT,
  type CoreSettings,
  type DeviceKind,
  type EngineInfo,
  type HomeView,
  type ModuleInfo,
  type PairedDevice,
  type PairingCode,
} from '../lib/client/bindings';
import type { DeviceInfo, Saved, Transport } from '../lib/client/transport';
import { CONTRACT as APPLY } from '../modules/apply/types';
import { CONTRACT as MAIL } from '../modules/mail/types';
import { CONTRACT as MONEY } from '../modules/money/types';
import { CONTRACT as RESUME } from '../modules/resume/types';
import { type FakeApply, fakeApply } from './fake-apply';
import { type FakeMail, fakeMail } from './fake-mail';
import { type FakeMoneyOptions, fakeMoney } from './fake-money';
import { type FakeResume, fakeResume } from './fake-resume';

type Params = Record<string, never> & {
  id: string;
  enabled: boolean;
  patch: Partial<CoreSettings>;
  module: string;
  name: string;
  input: Record<string, string>;
  undo: { module: string; token: string };
};

type Id = 'mail' | 'apply' | 'money' | 'resume';
const NAMES: Record<Id, string> = {
  mail: 'Mail',
  apply: 'Auto Apply',
  money: 'Transactions',
  resume: 'Resume',
};
const CONTRACTS: Record<Id, string> = { mail: MAIL, apply: APPLY, money: MONEY, resume: RESUME };

const module = (id: Id): ModuleInfo => ({
  contract: CONTRACTS[id],
  id,
  name: NAMES[id],
  description:
    id === 'apply' ? 'Applies to jobs from the links you give it' : `${NAMES[id]} module`,
  prerequisites: [],
  status: { state: 'on' },
  settings: [],
  links: [],
});

export type FakeOptions = {
  modules?: Id[];
  /** Why Mail could not give Transactions statements now, such as having no account. */
  noMail?: string;
  /** Why Mail could not give Auto Apply codes now, such as being turned off. */
  noCodes?: string;
  /** Why Mail could give Auto Apply nothing about replies now. */
  noReplies?: string;
  /** What Auto Apply holds, where it differs from the invented jobs. */
  apply?: FakeApply;
  engine?: Partial<EngineInfo>;
  settings?: Partial<CoreSettings>;
  /** Modules that failed to start, with why; `retry` is what starting them again reports. */
  failed?: { id: Id; reason: string; retry: string };
  /** Offer the first mail under Home's new mail. */
  fresh?: boolean;
  money?: FakeMoneyOptions;
  /** Transactions describes a setting the engine can refuse, as some module's might. */
  limit?: boolean;
  /** The waiting rows' button archives at once, without opening the item. */
  quick?: boolean;
  /** Put a date under Home's coming up and a payment, with Undo, under its activity. */
  past?: boolean;
  /** Every module is turned off. */
  off?: boolean;
  /** The waiting rows' button label. */
  action?: string;
  /** The device the interface runs on; the engine's own Mac unless said. */
  device?: Partial<DeviceInfo>;
  /** Activity, newest first. */
  activity?: Partial<ActivityEntry>[];
  /** Devices already paired. */
  paired?: PairedDevice[];
  browser?: Partial<BrowserAccess>;
  /** Contracts that differ from this interface's. */
  contracts?: Partial<Record<Id, string>>;
  /** What the engine says when pairing is tried. */
  refuses?: string;
  /** How long a new code lasts. */
  secondsLeft?: number;
  /** AI connections; none, and no tools found, unless said. */
  ai?: FakeAi;
  /** Mail cannot be turned on until it has an AI connection. */
  needsAi?: boolean;
  /** Mail can ask AI for a reply. */
  mailAi?: boolean;
  /** What Resume holds, where it differs from the invented work. */
  resume?: FakeResume;
  /** What Mail holds, where it differs from three short mails. */
  mail?: FakeMail;
};

export type FakeAi = {
  tools?: boolean;
  found?: AiFound[];
  connections?: (Partial<AiConnection> & Pick<AiConnection, 'id' | 'name' | 'target'>)[];
  choices?: Record<string, AiChoice>;
  /** What an endpoint answers when asked for its models; absent when it cannot be asked. */
  models?: string[];
  /** What the requests came to; nothing unless said. */
  usage?: Partial<Record<'month' | 'all', AiUsageView>>;
  /** The requests made, newest first, listed two at a time. */
  requests?: AiRequestRow[];
};

const NO_USAGE: AiUsageView = {
  total: {
    requests: 0,
    failed: 0,
    tokensIn: null,
    tokensOut: null,
    fresh: null,
    cacheRead: null,
    cacheWritten: null,
    thinking: null,
    usd: null,
    usdWorkedOut: 0,
    noCost: 0,
    priced: 0,
  },
  rows: [],
  models: [],
  connections: [],
  days: [],
  unpriced: [],
};

export const MAC = 'Sam’s MacBook';

/** A phone paired with the Mac. */
export const PHONE: Partial<DeviceInfo> = {
  platform: 'android',
  name: 'Sam’s phone',
  role: 'companion',
  engineName: MAC,
  canPair: true,
};

const SAVED = ['engine_info', 'modules_list', 'settings_get', 'home', 'module_query'];
const PAGE = 3;

const entry = (partial: Partial<ActivityEntry>, id: number): ActivityEntry => ({
  id,
  module: 'mail',
  kind: 'reply',
  title: `Reply ${id}`,
  detail: 'Ada Vale',
  at: '2026-12-26T10:00',
  item: null,
  device: MAC,
  here: true,
  state: 'done',
  count: 1,
  undo: null,
  undoneAt: null,
  ...partial,
});

export function fakeEngine(options: FakeOptions = {}) {
  const ids = options.modules ?? ['mail', 'money'];
  const calls: { method: string; params: unknown }[] = [];
  let settings: CoreSettings = {
    theme: 'light',
    textSize: 'standard',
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
  const modules = ids.map(module);
  for (const m of modules) {
    const differs = options.contracts?.[m.id as Id];
    if (differs) m.contract = differs;
  }
  let device: DeviceInfo = {
    platform: 'macos',
    name: 'This Mac',
    role: 'engine',
    engineName: null,
    removed: false,
    canPair: false,
    ...options.device,
  };
  const count = options.activity?.length ?? 0;
  const activity = (options.activity ?? []).map((a, i) => entry(a, count - i));
  let written = count;
  let paired = [...(options.paired ?? [])];
  let pairing: PairingCode | null = null;
  let browser: BrowserAccess = {
    enabled: false,
    state: 'off',
    address: null,
    ...options.browser,
  };
  const devicesView = () => ({ devices: paired, pairing, browser });
  const copies = new Map<string, Saved>();
  const copyKey = (method: string, params: unknown) =>
    `${method} ${JSON.stringify(params ?? null)}`;
  if (options.off) for (const m of modules) m.status = { state: 'off' };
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
        group: 'Writing',
        control: { type: 'text', default: 'Sam', multiline: false, placeholder: null },
      },
    ];
  }
  mailInfo?.settings.unshift({
    key: 'frequency',
    label: 'Check for mail',
    help: null,
    group: null,
    control: {
      type: 'choice',
      default: '5',
      options: ['5', '15', '30', '60'].map((value) => ({ value, label: `Every ${value} minutes` })),
    },
  });
  const applyInfo = modules.find((m) => m.id === 'apply');
  if (applyInfo) {
    applyInfo.settings = [
      {
        key: 'mail_codes',
        label: 'Get sign-up codes from Mail',
        help: 'While signing up, Claude sees your newest mails and opens the one it needs.',
        group: null,
        control: { type: 'toggle', default: false },
      },
      {
        key: 'replies',
        label: 'Follow replies in Mail',
        help: 'Mail hands over mails about your applications for AI to read. Sender, subject, time and one sentence are kept.',
        group: null,
        control: { type: 'toggle', default: false },
      },
      {
        key: 'resumes',
        label: 'Use resumes from Resume',
        help: 'Resume makes the one each job is sent.',
        group: null,
        control: { type: 'toggle', default: false },
      },
    ];
    applyInfo.links = [
      { from: 'mail', setting: 'mail_codes', unavailable: options.noCodes ?? null },
      { from: 'mail', setting: 'replies', unavailable: options.noReplies ?? null },
      { from: 'resume', setting: 'resumes', unavailable: null },
    ];
  }
  const moneyInfo = modules.find((m) => m.id === 'money');
  // Only where a test says how Transactions stands, as with its figure.
  if (moneyInfo && options.money) {
    moneyInfo.settings = [
      {
        key: 'mail_statements',
        label: 'Get statements from Mail',
        help: 'Mail hands over the files of statement mails from senders you approve.',
        group: null,
        control: { type: 'toggle', default: false },
      },
      {
        key: 'guess_categories',
        label: 'Guess categories with AI',
        help: 'AI is sent the names of businesses nobody placed. Never people or amounts.',
        group: 'Categories',
        control: { type: 'toggle', default: false },
      },
    ];
    moneyInfo.links = [
      { from: 'mail', setting: 'mail_statements', unavailable: options.noMail ?? null },
    ];
  }
  if (moneyInfo && options.limit) {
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
    group: 'Writing',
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
  if (options.needsAi && mailInfo) {
    mailInfo.status = { state: 'off' };
    mailInfo.prerequisites = [{ id: 'ai_connection', label: 'An AI connection', met: false }];
  }
  let connections: AiConnection[] = (options.ai?.connections ?? []).map((c, i) => ({
    hasKey: false,
    status: { state: 'untested' },
    isDefault: i === 0,
    ...structuredClone(c),
  }));
  const choices: Record<string, AiChoice> = { ...options.ai?.choices };
  let added = connections.length;
  const refusals: Record<string, { code: string; message: string }> = {};
  const aiView = (): AiView => ({
    tools: options.ai?.tools ?? true,
    connections,
    modules: modules.map((m) => ({ module: m.id, choice: choices[m.id] ?? { use: 'default' } })),
  });
  const invalid = (text: string) => ({ code: 'validation', message: text, details: null });
  const connection = (id: string) => {
    const found = connections.find((c) => c.id === id);
    if (!found) throw { code: 'not_found', message: 'No such connection.', details: null };
    return found;
  };
  function saveConnection(draft: AiDraft) {
    const before = draft.id ? connection(draft.id) : null;
    const { target } = draft;
    if (!draft.name.trim()) throw invalid('Give this connection a name.');
    if (target.kind === 'endpoint' && !/^https?:\/\//.test(target.address))
      throw invalid('Enter a full address starting with http:// or https://');
    const moved =
      before?.hasKey &&
      before.target.kind === 'endpoint' &&
      target.kind === 'endpoint' &&
      before.target.address !== target.address;
    if (moved && draft.key === null) throw invalid('Enter the key again for the new address.');
    const next: AiConnection = {
      id: before?.id ?? `c${++added}`,
      name: draft.name,
      target,
      hasKey: target.kind === 'endpoint' && (draft.key === null ? !!before?.hasKey : !!draft.key),
      status: { state: 'untested' },
      isDefault: before?.isDefault ?? !connections.length,
    };
    connections = before
      ? connections.map((c) => (c.id === next.id ? next : c))
      : [...connections, next];
    return aiView();
  }
  function removeConnection(id: string) {
    const gone_ = connection(id);
    connections = connections.filter((c) => c.id !== id);
    for (const [module_, choice] of Object.entries(choices))
      if (choice.use === 'connection' && choice.id === id) delete choices[module_];
    const next = gone_.isDefault ? connections[0] : undefined;
    if (next) next.isDefault = true;
    const also = next ? ` ${next.name} is now the default.` : '';
    return { message: `${gone_.name} removed.${also}`, undo: null };
  }
  const stored: Record<string, string | boolean> = {};
  /** Calls waiting to be let through, by method. */
  const gates: { method: string; open: Promise<void> }[] = [];
  const mail = fakeMail({ ai: !!options.mailAi, ...options.mail });
  const apply = fakeApply(options.apply);
  const resume = fakeResume(options.resume);
  const money = fakeMoney(options.money);
  // What Transactions writes in Activity, newest first, as the engine does.
  money.onRecord((w) => {
    const item = w.item ? { module: 'money', id: w.item } : null;
    const undo = w.token ? { module: 'money', token: w.token } : null;
    const state = w.failed ? ('failed' as const) : ('done' as const);
    const { title, detail } = w;
    activity.unshift(
      entry(
        { module: 'money', title, detail, item, undo, state, at: '2026-12-26T10:20' },
        ++written,
      ),
    );
  });
  money.onChange(() => changed());
  money.onAmend((token, title) => {
    const found = activity.find((a) => a.undo?.token === token);
    if (found) Object.assign(found, { title, undo: null });
  });
  const history: (() => void)[] = [];
  const on = (id: string) => modules.some((m) => m.id === id && m.status.state === 'on');

  function home(): HomeView {
    return {
      now: { date: '2026-12-26', time: '10:20' },
      // The real Mail offers nothing waiting; these exercise the shell's waiting list.
      waiting: [
        ...(on('mail')
          ? mail.waiting().map((m) => ({
              item: { module: 'mail', id: m.id },
              title: m.failed ? `Not sent: ${m.subject}` : `Reply to ${m.who}`,
              subtitle: m.subject,
              since: '1 h',
              action: m.failed ? 'Open' : (options.action ?? 'Reply'),
              quickAct: options.quick ? { name: 'archive', input: { id: m.id } } : null,
            }))
          : []),
        ...(on('apply') ? apply.waiting() : []),
        // Only where a test says how Transactions stands, so other tests' lists stay theirs.
        ...(on('money') && options.money ? money.waiting() : []),
      ],
      figures: modules
        .filter((m) => m.status.state === 'on')
        // One with nothing to show has no figure at all.
        .filter((m) => !(m.id === 'money' && options.money && !money.figure()))
        .map((m) => ({
          module: m.id,
          figure:
            m.id === 'apply'
              ? apply.figure()
              : m.id === 'resume'
                ? resume.figure()
                : m.id === 'money' && options.money
                  ? money.figure()!
                  : {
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
            entry(
              {
                module: 'money',
                title: 'Corner Market',
                detail: 'Groceries',
                undo: { module: 'money', token: 'u1' },
              },
              1,
            ),
          ]
        : activity.slice(0, 5),
    };
  }

  const params = (p: unknown) => p as Record<string, unknown> | null;
  function answer(method: string, p: Params): unknown {
    switch (method) {
      case 'engine_info':
        return {
          version: '0.1.0',
          contract: CONTRACT,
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
        if (p.module === 'mail') return mail.query(p.name, p.input);
        if (p.module === 'apply') return apply.query(p.name, p.input);
        if (p.module === 'resume') return resume.query(p.name, p.input);
        return money.query(p.name, p.input);
      case 'module_settings_get':
      case 'module_setting_set': {
        const q = p as unknown as { key?: string; value?: string | boolean };
        if (q.key === 'limit' && !(Number(q.value) > 0)) {
          throw { code: 'validation', message: 'Enter a limit above zero.', details: null };
        }
        if (q.key) stored[q.key] = q.value!;
        if (q.key === 'mail_statements') money.setMail(q.value === true);
        return { signature: 'Sam', ...stored };
      }
      case 'module_data_remove':
        return { message: 'Data removed.', undo: null };
      case 'module_act': {
        if (p.module === 'money') {
          const done = money.act(p.name, p.input);
          const undo = done.undo ? { module: 'money', token: done.token } : null;
          return { message: done.message, undo };
        }
        const by = { mail, apply, resume }[p.module as Exclude<Id, 'money'>];
        const done = by.act(p.name, p.input);
        if (done.undo) history.push(done.undo);
        const can = done.undo || done.token.startsWith('send:');
        const undo = can ? { module: p.module, token: done.token } : null;
        return { message: done.message, undo };
      }
      case 'undo':
        {
          const of = p.undo as { module: string; token: string };
          if (of.module === 'money' && of.token.startsWith('money:')) {
            const answer = money.undo(of.token);
            const done = activity.find((a) => a.undo?.token === of.token);
            if (done) Object.assign(done, { undoneAt: '2026-12-26T10:24', undo: null });
            return answer;
          }
        }
        {
          const token = (p.undo as { token: string }).token;
          const done = activity.find((a) => a.undo?.token === token);
          if (done) {
            done.undoneAt = '2026-12-26T10:24';
            done.undo = null;
          }
        }
        if ((p.undo as { token: string }).token.startsWith('send:'))
          mail.takeBack((p.undo as { token: string }).token);
        else history.pop()?.();
        return { message: 'Undone.', undo: null };
      case 'activity_page': {
        const q = (params(p) ?? {}) as {
          before?: number;
          module?: string;
          device?: string;
          words?: string;
        };
        const nameOf = (m: string | null) => modules.find((x) => x.id === m)?.name ?? 'Talaria';
        const words = (q.words ?? '').toLowerCase().split(/\s+/).filter(Boolean);
        const found = activity.filter(
          (a) =>
            (q.before === undefined || a.id < q.before) &&
            (!q.module || (a.module ?? 'talaria') === q.module) &&
            (!q.device || a.device === q.device) &&
            words.every((w) =>
              `${a.title} ${a.detail} ${nameOf(a.module)} ${a.device}`.toLowerCase().includes(w),
            ),
        );
        return {
          entries: found.slice(0, PAGE),
          next: found.length > PAGE ? found[PAGE - 1]!.id : null,
          modules: [...new Set(activity.map((a) => a.module ?? 'talaria'))],
          devices: [...new Set(activity.map((a) => a.device))],
        };
      }
      case 'devices_list':
        return devicesView();
      case 'device_pair_start': {
        const kind = (p as unknown as { kind: DeviceKind }).kind;
        const phone = kind === 'android';
        pairing = {
          kind,
          qr: 'M0 0h7v7h-7z',
          qrSize: 33,
          address: phone ? 'sams-macbook.local' : 'https://sams-macbook.example.ts.net',
          code: '4821 0937',
          secondsLeft: options.secondsLeft ?? 120,
        };
        return devicesView();
      }
      case 'device_pair_cancel':
        pairing = null;
        return devicesView();
      case 'device_remove':
        paired = paired.filter((d) => d.id !== p.id);
        return devicesView();
      case 'browser_access_set':
        browser = p.enabled
          ? { enabled: true, state: 'ready', address: 'https://sams-macbook.example.ts.net' }
          : { enabled: false, state: 'off', address: null };
        return devicesView();
      case 'ai_view':
        return aiView();
      case 'ai_usage':
        return (
          options.ai?.usage?.[(p as unknown as { period: 'month' | 'all' }).period] ?? NO_USAGE
        );
      case 'ai_requests': {
        const older = (options.ai?.requests ?? []).filter((r) => r.id < Number(p.before ?? 1e9));
        return { requests: older.slice(0, 2), next: older.length > 2 ? older[1]!.id : null };
      }
      case 'ai_found':
        return options.ai?.found ?? [];
      case 'ai_models':
        if (!options.ai?.models) throw invalid('Could not ask for the models.');
        return options.ai.models;
      case 'ai_connection_save':
        return saveConnection((p as unknown as { draft: AiDraft }).draft);
      case 'ai_connection_remove':
        return removeConnection(p.id);
      case 'ai_connection_test':
        connection(p.id).status = { state: 'testing' };
        return aiView();
      case 'ai_default_set':
        connection(p.id);
        for (const c of connections) c.isDefault = c.id === p.id;
        return aiView();
      case 'ai_module_set':
        choices[p.module] = (p as unknown as { choice: AiChoice }).choice;
        return aiView();
      default:
        throw { code: 'not_found', message: `No method ${method}.`, details: null };
    }
  }

  let down = false;
  let lost: { code: string; message: string } | null = null;
  let frozen: Promise<void> | null = null;
  let changed: (modules?: string[] | null) => void = () => {};
  let checking = () => {};
  let silent = () => {};

  function become(next: Partial<DeviceInfo>) {
    device = { ...device, ...next };
    return device;
  }
  const connect = async (): Promise<DeviceInfo> => {
    if (options.refuses) throw { code: 'validation', message: options.refuses, details: null };
    return become({ role: 'companion', engineName: MAC, removed: false });
  };

  const transport: Transport = {
    async device() {
      return { ...device };
    },
    async send(method, params) {
      calls.push({ method, params });
      // This device's own look is answered by the device itself.
      const own =
        device.role !== 'engine' &&
        method === 'settings_set' &&
        Object.keys((params as { patch: object }).patch).every(
          (key) => key === 'theme' || key === 'textSize',
        );
      if (down && !own) throw new TypeError('Failed to fetch');
      // Saying a mail was seen is no change the user waits for.
      const seen = (params as { name?: string } | null)?.name === 'opened';
      if (frozen && method === 'module_act' && !seen) {
        const thawed = frozen;
        frozen = null;
        await thawed;
        throw { code: 'unreachable', message: 'Could not reach your Mac.' };
      }
      if (lost && method === 'module_act' && !seen) {
        checking();
        const error = lost;
        await new Promise((r) => setTimeout(r, 30));
        throw error;
      }
      const refusal = refusals[method];
      if (refusal) {
        delete refusals[method];
        throw { details: null, ...refusal };
      }
      const reply = structuredClone(answer(method, (params ?? {}) as Params));
      if (SAVED.includes(method)) {
        const asked = (params as { module?: string } | null)?.module;
        copies.set(copyKey(method, params), {
          value: structuredClone(reply),
          at: Date.now(),
          contract:
            method === 'module_query'
              ? modules.find((m) => m.id === asked)!.contract
              : (options.engine?.contract ?? CONTRACT),
        });
      }
      const at = gates.findIndex((g) => g.method === method);
      if (at >= 0) await gates.splice(at, 1)[0]!.open;
      return reply;
    },
    async saved(method, params) {
      return device.role === 'companion'
        ? structuredClone(copies.get(copyKey(method, params)) ?? null)
        : null;
    },
    pair: {
      scan: connect,
      code: connect,
      leave: async () => become({ role: 'none', engineName: null }),
    },
    onChecking(listener) {
      checking = listener;
      return () => {};
    },
    onSilence(listener) {
      silent = listener;
      return () => {};
    },
    subscribe(onChange) {
      changed = (modules = null) => onChange(modules);
      return () => {};
    },
  };

  return {
    transport,
    calls,
    money,
    modules,
    resume,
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
    /** A device finishes pairing with the code being shown. */
    pairs(joined: PairedDevice) {
      paired = [...paired, joined];
      pairing = null;
      changed();
    },
    /** The engine ends the code, as after three wrong tries. */
    ends() {
      pairing = null;
      changed();
    },
    /** This device is removed by the Mac. */
    remove() {
      become({ role: 'none', removed: true, engineName: MAC });
      changed();
    },
    /** A connection's test ends: it works, unless there is a reason it did not. */
    tested(id: string, reason?: string) {
      connection(id).status = reason ? { state: 'failed', reason } : { state: 'working' };
      changed();
    },
    /** What Auto Apply holds. Call `changed` after touching it. */
    apply,
    /** What Mail holds. Call `changed` after touching it. */
    mail,
    /** AI has written a reply to a mail. */
    wrote(id: string, text: string, tone: 'brief' | 'neutral' | 'warm' = 'neutral') {
      mail.wrote(id, text, tone);
      changed();
    },
    /** Where writing a reply stands. */
    writing(id: string, writing: Parameters<typeof mail.writing>[1]) {
      mail.writing(id, writing);
      changed();
    },
    /** The next `method` call is refused. */
    refuse(method: string, message: string, code = 'validation') {
      refusals[method] = { code, message };
    },
    /** A change's answer is lost, and what is heard in the end. */
    lose(error: { code: string; message: string }) {
      lost = error;
    },
    /** The next change waits, and ends unsent: the Mac never had it. */
    freeze() {
      let release = () => {};
      frozen = new Promise<void>((resolve) => {
        release = resolve;
      });
      return () => release();
    },
    /** Add an entry to Activity, newest first. */
    log(partial: Partial<ActivityEntry>) {
      activity.unshift(entry(partial, (activity[0]?.id ?? 0) + 1));
      changed();
    },
    /** The change stream goes quiet. */
    silence: () => {
      down = true;
      silent();
    },
    /** Drop what was saved of one method, as a saved copy that never held it. */
    forget(method: string) {
      for (const key of copies.keys()) if (key.startsWith(`${method} `)) copies.delete(key);
    },
    /** As if what is saved of one method had been read under another contract. */
    savedUnder(method: string, contract: string) {
      for (const [key, copy] of copies) {
        if (key.startsWith(`${method} `)) copies.set(key, { ...copy, contract });
      }
    },
    /** Answer again. */
    recover() {
      down = false;
    },
    /** Signal that something changed, as the engine does. */
    changed: (modules: string[] | null = null) => changed(modules),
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
