/** What Resume says, in the user's words. */
import { whenSeen } from '../../shell/dates';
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

export const when = (at: string) => (at ? whenSeen(at).replace(/^./, (c) => c.toUpperCase()) : '');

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

/** Text without its bold marks. */
export const plain = (text: string) => text.replaceAll('**', '');
