/** What managing folders, moving mail and the first run share. */
import type { AiView } from '../../lib/client/bindings';
import type { IconName } from '../../lib/design/icons';
import { ICONS } from '../../lib/design/icons';
import type { ScreenHost } from '../../lib/modules/types';
import { PRESS_GUARD } from '../../shell/modal-controller.svelte';
import { queries } from './adapter';
import type { MailFolder, MailFolderView, MailOverview, MailSection, MailSorting } from './types';

export type Folder = Omit<MailFolder, 'senders' | 'line' | 'fresh' | 'folded' | 'sections'> & {
  sections: (Pick<MailSection, 'id' | 'name' | 'about'> & { count: number | null })[];
};

const folderView = (host: ScreenHost, id: string) =>
  host.query('folder', { id }) as Promise<MailFolderView>;

/** Asks for one of the adapter's changes and says how it went. */
export const send = (host: ScreenHost, change: { name: string; input: unknown }) =>
  host.act(change.name, change.input);

/** The starting folders' icons, which `sorting` does not give. */
const STARTING: Record<string, string> = {
  jobs: 'briefcase',
  banking: 'bank',
  shopping: 'bag',
  travel: 'plane',
  accounts: 'key',
  people: 'people',
  reading: 'book',
  social: 'chat',
};

export const folderIcon = (icon: string): IconName => (icon in ICONS ? (icon as IconName) : 'tag');

/**
 * The folders and their sections. Until sorting is on the overview names none, so they are read
 * one by one from what the first run shows.
 */
export async function folderTree(host: ScreenHost, sorting?: MailSorting): Promise<Folder[]> {
  const overview: MailOverview = await queries.overview(host.query);
  if (overview.folders.length) return overview.folders;
  if (!overview.mailbox.address) return [];
  const list = (sorting ?? (await queries.sorting(host.query))).folders;
  const views: MailFolderView[] = await Promise.all(list.map((f) => folderView(host, f.id)));
  return views.map((view, i) => ({
    id: view.id,
    name: view.name,
    about: view.about,
    icon: STARTING[view.id] ?? '',
    form: 'mail',
    hidden: false,
    count: list[i]!.count,
    // A folder without sections answers with itself as its one section.
    sections: view.sections
      .filter((s) => s.id !== view.id)
      .map((s) => ({ id: s.id, name: s.name, about: s.about, count: null })),
  }));
}

export const mails = (n: number) => (n === 1 ? '1 mail' : `${n} mails`);

/**
 * One press at a time, and none for a moment after it: what moved under the pointer is not
 * pressed by the second click of a double one.
 */
export function guard() {
  let busy = $state(false);
  return {
    get busy() {
      return busy;
    },
    async run(work: () => Promise<unknown>) {
      if (busy) return;
      busy = true;
      try {
        await work();
      } finally {
        setTimeout(() => {
          busy = false;
        }, PRESS_GUARD);
      }
    },
  };
}

/**
 * The connection Mail reads with and its model for light work: `null` when there is none. Claude
 * takes Haiku for it unless told otherwise, others the connection's own model.
 */
export function readingModel(ai: AiView) {
  const choice = ai.modules.find((m) => m.module === 'mail')?.choice ?? { use: 'default' };
  if (choice.use === 'off') return null;
  const found = ai.connections.find((c) =>
    choice.use === 'connection' ? c.id === choice.id : c.isDefault,
  );
  if (!found) return null;
  const { target } = found;
  const own = target.kind === 'tool' && target.tool === 'claude' ? 'Haiku' : target.model;
  return { name: found.name, model: found.lightModel || own || '' };
}

/** Eight mails are read in about twenty seconds. */
export function readingTime(conversations: number): string {
  const seconds = Math.ceil(conversations / 8) * 20;
  if (seconds < 60) return 'less than a minute';
  const minutes = Math.ceil(seconds / 60);
  return minutes === 1 ? 'about a minute' : `about ${minutes} minutes`;
}
