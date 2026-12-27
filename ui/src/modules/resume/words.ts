/** What Resume says, in the user's words. */
import { dayBefore, shortDate } from '../../shell/dates';
import type {
  ResumeAbout,
  ResumeEntry,
  ResumeEntryKind,
  ResumeHighlight,
  ResumeKind,
  ResumeMet,
  ResumePageRow,
  ResumeSkills,
} from './types';

export const counted = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export const ENTRY_KINDS: Record<ResumeEntryKind, string> = {
  job: 'Job',
  research: 'Research',
  project: 'Project',
  education: 'Education',
  position: 'Position',
  achievement: 'Achievement',
};

export const MET: Record<ResumeMet, string> = {
  shown: 'Shown',
  stretched: 'Close skill',
  gap: 'Gap',
};

export const joined = (...parts: (string | null | undefined)[]) =>
  parts.filter(Boolean).join(' · ');

export const pageTitle = (page: Pick<ResumePageRow, 'name' | 'company'>) =>
  page.company && !page.name.includes(page.company)
    ? page.name
      ? `${page.name} at ${page.company}`
      : page.company
    : page.name || 'Tailored resume';

/** Where a page stands, in a few words. */
export function pageState(page: ResumePageRow): string {
  if (page.state === 'making') return page.note || 'Making';
  if (page.state === 'failed') return 'Could not be made';
  if (page.stale) return 'Your work changed since';
  return page.taken ? 'Ready, sent to Auto Apply' : 'Ready';
}

/** A moment of the engine's, such as "2026-12-26T09:42", told from the engine's date. */
export function when(at: string, today: string): string {
  const date = at.slice(0, 10);
  if (!date) return '';
  const time = at.slice(11, 16);
  // Asked for by what shows no dates.
  if (!today) return shortDate(date);
  if (date === today) return `Today at ${time}`;
  return date === dayBefore(today) ? `Yesterday at ${time}` : shortDate(date);
}

/** Within a sentence only these two lose their capital. */
export const within = (date: string) => date.replace(/^(Today|Yesterday)/, (d) => d.toLowerCase());

/** A page written for a posting, with or without the job's company and title. */
export const isTailored = (page: { company: string; posting?: string | null }) =>
  !!page.company || !!page.posting;

/** Whether the words of a page name a skill. */
export const names = (text: string, skill: string) =>
  new RegExp(`(^|[^\\w+#])${skill.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}($|[^\\w+#])`, 'i').test(
    text,
  );

export const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

export const isFresh = (h: ResumeHighlight) => h.mark === 'new' || h.mark === 'changed';
/** Not looked at, then waiting for a yes or no, then the rest. */
const rank = (h: ResumeHighlight) => (isFresh(h) ? 0 : h.mark === 'none' ? 2 : 1);
export const freshFirst = (highlights: ResumeHighlight[]) =>
  [...highlights].sort((a, b) => rank(a) - rank(b));
export const entriesFreshFirst = (entries: ResumeEntry[], first?: string) => {
  const of = (e: ResumeEntry) => (e.id === first ? -1 : Math.min(2, ...e.highlights.map(rank)));
  return [...entries].sort((a, b) => of(a) - of(b));
};

/** What is inside each settings subpage, and what is missing there. */
export function summaries(about: ResumeAbout, kinds: ResumeKind[], skills: ResumeSkills) {
  const missing = [about.name ? '' : 'Your name is missing', about.email ? '' : 'No email yet']
    .filter(Boolean)
    .join(', ');
  return {
    about: missing || [about.name, about.title].filter(Boolean).join(', '),
    kinds: kinds.map((k) => k.name).join(', ') || 'None yet',
    skills:
      [
        skills.skills.length ? counted(skills.skills.length, 'skill') : '',
        skills.stretched.length ? counted(skills.stretched.length, 'close skill') : '',
      ]
        .filter(Boolean)
        .join(', ') || 'None yet',
  };
}

/**
 * The order things were in when first shown, so that nothing moves under the user as it changes.
 * What arrives later goes first.
 */
export function steady<T extends { id: string }>(sort: (items: T[]) => T[]) {
  let order: string[] = [];
  return (items: T[]): T[] => {
    const added = sort(items.filter((i) => !order.includes(i.id))).map((i) => i.id);
    order = [...added, ...order];
    return [...items].sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  };
}

/** Text without its bold marks. */
export const plain = (text: string) => text.replaceAll('**', '');
