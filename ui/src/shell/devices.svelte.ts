/** Settings, Devices: what the engine says about paired devices, and the code being shown. */
import { tick } from 'svelte';
import type { DeviceKind, DevicesView, PairedDevice } from '../lib/client/bindings';
import { type App, type Layer, messageOf } from './store.svelte';

export class DevicesController {
  view = $state.raw<DevicesView | null>(null);
  failed = $state('');
  /** Which kind of device is being added. */
  kind = $state<DeviceKind>('android');
  /** When the code on screen stops working; 0 before there is one. */
  until = $state(0);
  now = $state(0);
  #adding: Layer | null = null;
  /** The devices paired before the code was shown, to know a new one. */
  #known = new Set<string>();

  constructor(private app: App) {}

  /** Someone is looking, so every change is worth reading again. */
  get watched(): boolean {
    return !!this.#adding || (!!this.app.find('settings') && this.app.settingsPane === 'devices');
  }

  get secondsLeft(): number {
    return Math.max(0, Math.ceil((this.until - this.now) / 1000));
  }

  async load() {
    try {
      this.#took(await this.app.client.call('devices_list', null));
    } catch (error) {
      this.app.noteFailure(error);
      this.failed = messageOf(error);
    }
  }

  #took(view: DevicesView) {
    this.view = view;
    this.failed = '';
    if (!this.#adding) return;
    const joined = view.devices.find((d) => !this.#known.has(d.id));
    if (!joined) return;
    const layer = this.#adding;
    this.#adding = null;
    this.app.close(layer);
    this.app.toasts.show(`${joined.name} is paired.`, () => void this.#remove(joined.id));
  }

  /** Show the dialog with a code for a new device. */
  async add() {
    if (this.app.offline) return this.app.toasts.show(this.app.offlineReason);
    if (!this.view) await this.load();
    this.#known = new Set(this.view?.devices.map((d) => d.id));
    this.until = 0;
    this.#adding = this.app.open({ kind: 'adddevice' });
    // Opened from the command menu there is nothing behind to go back to but this button.
    const back = this.#adding.back;
    this.#adding.returnFocus = () => {
      const button = document.querySelector<HTMLElement>('[data-f="adddevice"]');
      (button ?? back)?.focus({ preventScroll: true });
    };
    await this.start(this.kind);
  }

  /** A new code for that kind of device. A browser needs browser access first. */
  async start(kind: DeviceKind) {
    this.kind = kind;
    this.until = 0;
    if (kind === 'browser' && this.view?.browser.state !== 'ready') return;
    await this.#change(async () => {
      const view = await this.app.client.call('device_pair_start', { kind });
      this.now = Date.now();
      this.until = view.pairing ? this.now + view.pairing.secondsLeft * 1000 : 0;
      this.#took(view);
    });
  }

  /** The dialog has gone; a code nobody is looking at is ended. */
  closed() {
    if (!this.#adding) return;
    this.#adding = null;
    void this.#change(async () => {
      this.view = await this.app.client.call('device_pair_cancel', null);
    });
  }

  async setBrowser(enabled: boolean) {
    await this.#change(async () => {
      this.#took(await this.app.client.call('browser_access_set', { enabled }));
    });
    if (this.#adding && this.kind === 'browser') await this.start('browser');
  }

  remove(device: PairedDevice) {
    this.app.confirm(
      `Remove ${device.name}?`,
      device.current
        ? 'This device loses access at once and its saved copy is erased. You can pair it again later.'
        : device.kind === 'browser'
          ? 'It loses access at once.'
          : 'It loses access at once. Its saved copy is erased the next time it tries to connect.',
      'Remove',
      () => void this.#remove(device.id),
    );
  }

  async #remove(id: string) {
    const at = this.view?.devices.findIndex((d) => d.id === id) ?? 0;
    await this.#change(async () => {
      this.#took(await this.app.client.call('device_remove', { id }));
      await this.app.refresh();
    });
    await tick();
    // The row and its button have gone, or the toast that undid it.
    const active = document.activeElement;
    if (active && active !== document.body && active.getAttribute('role') !== 'dialog') return;
    const next = this.view?.devices[at];
    const target = next ? `[data-f="remove-${next.id}"]` : '[data-f="adddevice"]';
    document.querySelector<HTMLElement>(target)?.focus({ preventScroll: true });
  }

  #change(run: () => Promise<void>) {
    return this.app.attempt(run);
  }
}
