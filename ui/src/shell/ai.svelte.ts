/** Settings, AI: the connections the engine holds, the tools it found, and the form being filled. */
import type {
  AiChoice,
  AiConnection,
  AiDraft,
  AiFound,
  AiTool,
  AiView,
} from '../lib/client/bindings';
import { ApiError } from '../lib/client/client';
import { type App, messageOf } from './store.svelte';

export const TOOL_NAMES: Record<AiTool, string> = {
  claude: 'Claude',
  codex: 'Codex',
  command_code: 'Command Code',
};

export type AiField = 'name' | 'address' | 'key' | 'model' | 'token';

export type AiForm = {
  /** The connection being edited; null when adding one. */
  id: string | null;
  kind: 'endpoint' | 'tool';
  name: string;
  /** The name is the user's own, not filled in from the tool. */
  named: boolean;
  address: string;
  key: string;
  removeKey: boolean;
  endpointModel: string;
  toolModel: string;
  tool: AiTool;
  account: boolean;
  tokenFile: string;
  errors: Partial<Record<AiField, string>>;
};

const blank = (): AiForm => ({
  id: null,
  kind: 'endpoint',
  name: '',
  named: false,
  address: '',
  key: '',
  removeKey: false,
  endpointModel: '',
  toolModel: '',
  tool: 'claude',
  account: false,
  tokenFile: '',
  errors: {},
});

const FULL_ADDRESS = /^https?:\/\/[^\s/]+(\/\S*)?$/;

export const nameIn = (form: AiForm) =>
  form.named || form.kind === 'endpoint' ? form.name : TOOL_NAMES[form.tool];

export class AiController {
  view = $state.raw<AiView | null>(null);
  found = $state.raw<AiFound[] | null>(null);
  looking = $state(false);
  failed = $state('');
  form = $state<AiForm | null>(null);
  /** What the endpoint in the form says it has. */
  models = $state.raw<string[]>([]);
  saving = $state(false);
  /** The tools being added. */
  adding = $state.raw<AiTool[]>([]);
  #turn = 0;
  #shown = 0;
  #asked = 0;

  constructor(private app: App) {}

  get watched(): boolean {
    return !!this.app.find('settings') && this.app.settingsPane === 'ai';
  }

  /** Another engine, or none: nothing held belongs to it. */
  reset() {
    this.view = null;
    this.found = null;
    this.form = null;
    this.failed = '';
  }

  /** Settings has closed: what was typed stays, the key does not. */
  closed() {
    if (this.form) this.form.key = '';
  }

  /** An answer never replaces one that was asked for after it. */
  async #take(ask: () => Promise<AiView>): Promise<AiView> {
    const turn = ++this.#turn;
    const view = await ask();
    if (turn > this.#shown) {
      this.#shown = turn;
      this.view = view;
      this.failed = '';
      if (this.form?.id && !view.connections.some((c) => c.id === this.form?.id)) this.form = null;
    }
    return view;
  }

  async load() {
    try {
      await this.#take(() => this.app.client.call('ai_view', null));
    } catch (error) {
      this.app.noteFailure(error);
      this.failed = messageOf(error);
    }
  }

  /** Looking starts the tools to ask who is signed in, so only when the page is opened. */
  async look() {
    if (this.looking) return;
    this.looking = true;
    try {
      this.found = await this.app.client.call('ai_found', null);
    } catch (error) {
      // The rest of the page works without it.
      this.app.noteFailure(error);
    }
    this.looking = false;
  }

  /** Installed tools with no connection of their own yet. */
  get offered(): AiFound[] {
    if (!this.view?.tools) return [];
    const taken = this.view.connections.flatMap((c) =>
      c.target.kind === 'tool' && !c.target.token_file ? [c.target.tool] : [],
    );
    return (this.found ?? []).filter((f) => !taken.includes(f.tool));
  }

  /** Save, then test what was saved. Returns its id. */
  async #saveAndTest(draft: AiDraft): Promise<string | undefined> {
    const before = new Set(this.view?.connections.map((c) => c.id));
    const view = await this.#take(() => this.app.client.call('ai_connection_save', { draft }));
    const id = draft.id ?? view.connections.find((c) => !before.has(c.id))?.id;
    if (id) void this.test(id);
    void this.app.refresh();
    return id;
  }

  async add(tool: AiTool): Promise<string | undefined> {
    if (this.adding.includes(tool)) return;
    this.adding = [...this.adding, tool];
    const taken = new Set(this.view?.connections.map((c) => c.name));
    let name = TOOL_NAMES[tool];
    for (let n = 2; taken.has(name); n++) name = `${TOOL_NAMES[tool]} ${n}`;
    let id: string | undefined;
    await this.app.attempt(async () => {
      id = await this.#saveAndTest({
        id: null,
        name,
        target: { kind: 'tool', tool, model: null, token_file: null },
        key: null,
      });
    });
    this.adding = this.adding.filter((t) => t !== tool);
    return id;
  }

  async test(id: string) {
    const view = this.view;
    if (view?.connections.find((c) => c.id === id)?.status.state === 'testing') return;
    if (view && !this.app.offline) {
      // Said at once: the engine may take a while to answer.
      this.view = {
        ...view,
        connections: view.connections.map((c) =>
          c.id === id ? { ...c, status: { state: 'testing' } } : c,
        ),
      };
    }
    const ok = await this.app.attempt(() =>
      this.#take(() => this.app.client.call('ai_connection_test', { id })),
    );
    if (!ok) await this.load();
  }

  async makeDefault(id: string, undoable = true) {
    const was = this.view?.connections.find((c) => c.isDefault);
    const ok = await this.app.attempt(() =>
      this.#take(() => this.app.client.call('ai_default_set', { id })),
    );
    if (!ok || !undoable) return;
    const name = this.view?.connections.find((c) => c.id === id)?.name;
    this.app.toasts.show(
      `${name} is now the default.`,
      was ? () => void this.makeDefault(was.id, false) : undefined,
    );
  }

  remove(connection: AiConnection, done: () => void) {
    const others = this.view?.connections.filter((c) => c.id !== connection.id) ?? [];
    const next = connection.isDefault && others[0] ? `${others[0].name} becomes the default. ` : '';
    this.app.confirm(
      `Remove ${connection.name}?`,
      `${next}Modules using it go back to the default.`,
      'Remove',
      () =>
        void this.app.attempt(async () => {
          const outcome = await this.app.client.call('ai_connection_remove', { id: connection.id });
          await this.load();
          const undo = outcome.undo;
          this.app.toasts.show(
            outcome.message,
            undo ? () => void this.app.undoToken(undo) : undefined,
          );
          done();
          void this.app.refresh();
        }),
    );
  }

  async choose(module: string, choice: AiChoice) {
    const ok = await this.app.attempt(() =>
      this.#take(() => this.app.client.call('ai_module_set', { module, choice })),
    );
    if (ok) void this.app.refresh();
    return ok;
  }

  /* ---------- the form ---------- */

  open(connection?: AiConnection) {
    const form = blank();
    this.models = [];
    if (connection) {
      const { target } = connection;
      Object.assign(form, { id: connection.id, name: connection.name, named: true });
      if (target.kind === 'endpoint') {
        form.address = target.address;
        form.endpointModel = target.model;
      } else {
        Object.assign(form, {
          kind: 'tool',
          tool: target.tool,
          toolModel: target.model ?? '',
          account: !!target.token_file,
          tokenFile: target.token_file ?? '',
        });
      }
    }
    this.form = form;
    if (connection) void this.askModels();
  }

  cancel() {
    this.form = null;
  }

  /** The connection being edited. */
  get editing(): AiConnection | undefined {
    return this.view?.connections.find((c) => c.id === this.form?.id);
  }

  /** A saved key is for the address it was saved with. */
  get moved(): boolean {
    const was = this.editing;
    return (
      !!was?.hasKey &&
      was.target.kind === 'endpoint' &&
      this.form?.kind === 'endpoint' &&
      this.form.address.trim() !== was.target.address
    );
  }

  /** Suggestions for the model. Not getting any never gets in the way. */
  async askModels() {
    const form = this.form;
    const asked = ++this.#asked;
    this.models = [];
    if (form?.kind !== 'endpoint' || this.app.offline) return;
    const address = form.address.trim();
    if (!FULL_ADDRESS.test(address)) return;
    // The engine does not send a saved key to another address.
    const id = this.moved ? null : form.id;
    const key = form.removeKey ? '' : form.key || null;
    try {
      const models = await this.app.client.call('ai_models', { address, key, id });
      if (asked === this.#asked) this.models = models;
    } catch (error) {
      this.app.noteFailure(error);
    }
  }

  #problems(form: AiForm): AiForm['errors'] {
    const errors: AiForm['errors'] = {};
    if (!nameIn(form).trim()) errors.name = 'Give this connection a name.';
    if (form.kind === 'endpoint') {
      if (!FULL_ADDRESS.test(form.address.trim()))
        errors.address = 'Enter a full address starting with http:// or https://';
      if (this.moved && !form.key && !form.removeKey)
        errors.key = 'Enter the key again for the new address.';
      if (!form.endpointModel.trim()) errors.model = 'Enter the model to ask.';
    } else if (form.tool === 'claude' && form.account && !form.tokenFile.trim()) {
      errors.token = 'Enter where the token file is.';
    }
    return errors;
  }

  #draft(form: AiForm): AiDraft {
    const name = nameIn(form).trim();
    if (form.kind === 'endpoint') {
      return {
        id: form.id,
        name,
        target: {
          kind: 'endpoint',
          address: form.address.trim(),
          model: form.endpointModel.trim(),
        },
        key: form.removeKey ? '' : form.key || null,
      };
    }
    const account = form.tool === 'claude' && form.account;
    return {
      id: form.id,
      name,
      target: {
        kind: 'tool',
        tool: form.tool,
        model: form.toolModel.trim() || null,
        token_file: account ? form.tokenFile.trim() : null,
      },
      key: null,
    };
  }

  /** Returns the saved connection's id; nothing if it was not saved, with `errors` saying why. */
  async save(): Promise<string | undefined> {
    const form = this.form;
    if (!form || this.saving) return;
    form.errors = this.#problems(form);
    if (Object.keys(form.errors).length) return;
    this.saving = true;
    let id: string | undefined;
    await this.app.attempt(
      async () => {
        id = await this.#saveAndTest(this.#draft(form));
        // The key leaves memory with the form.
        form.key = '';
        this.form = null;
      },
      (error) => {
        if (!(error instanceof ApiError) || error.code !== 'validation') return false;
        form.errors = { [fieldFor(error.message, form.kind)]: error.message };
        return true;
      },
    );
    this.saving = false;
    return id;
  }
}

/** The field a refusal is most likely about. */
function fieldFor(message: string, kind: AiForm['kind']): AiField {
  const says = (words: RegExp) => words.test(message.toLowerCase());
  if (kind === 'endpoint') {
    if (says(/\bkey\b/)) return 'key';
    if (says(/\bmodel\b/)) return 'model';
    if (says(/\bname/)) return 'name';
    return 'address';
  }
  if (says(/token|file/)) return 'token';
  if (says(/\bmodel\b/)) return 'model';
  return 'name';
}
