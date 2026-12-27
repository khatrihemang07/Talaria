/** The link by which Mail hands statements over, as this device knows it. */
import { modulePane } from '../../shell/settings-index';
import type { App } from '../../shell/store.svelte';

export const MAIL_SETTING = 'mail_statements';

/** Whether Mail is a module here at all. */
export const hasMail = (app: App) => !!app.info('mail');

/** Why Mail could not give now, or nothing. */
export const unavailable = (app: App) =>
  app.info('money')?.links.find((l) => l.setting === MAIL_SETTING)?.unavailable ?? null;

/** Where it is mended: its account where Mail is on, else its own page. */
export const openMail = (app: App) =>
  app.openSettings(modulePane('mail', app.isOn('mail') ? 'google' : undefined));
