/** What the table is showing: what it asks the engine for, and how that is changed. */
import type {
  ApplyColumn,
  ApplyColumnFilter,
  ApplyGroupBy,
  ApplyListInput,
  ApplySort,
  ApplyStage,
} from './types';

export type ApplyView = {
  stage: ApplyStage | null;
  day: string | null;
  search: string;
  group: ApplyGroupBy;
  sort: ApplySort | null;
  filters: ApplyColumnFilter[];
  /** Groups the user opened or folded; the rest keep their own way. */
  folded: Record<string, boolean>;
  week: string | null;
};

export const DEFAULT_VIEW: ApplyView = {
  stage: null,
  day: null,
  search: '',
  group: 'stage',
  sort: null,
  filters: [],
  folded: {},
  week: null,
};

export const viewOf = (state: unknown): ApplyView => ({
  ...DEFAULT_VIEW,
  ...(state as Partial<ApplyView> | undefined),
});

export const filtered = (v: ApplyView) => !!(v.search || v.stage || v.day || v.filters.length);

/** What is over is folded until the user looks for something. */
export const isFolded = (v: ApplyView, id: string) =>
  v.folded[id] ?? (id === 'over' && !filtered(v));

export function listInput(v: ApplyView): ApplyListInput {
  const folded =
    v.group === 'none'
      ? []
      : [...new Set(['over', ...Object.keys(v.folded)])].filter(
          (id) => (id !== 'over' || v.group === 'stage') && isFolded(v, id),
        );
  return {
    group: v.group,
    ...(v.stage ? { stage: v.stage } : {}),
    ...(v.day ? { day: v.day } : {}),
    ...(v.search.trim() ? { search: v.search.trim() } : {}),
    ...(v.sort ? { sort: v.sort } : {}),
    ...(v.filters.length ? { filters: v.filters } : {}),
    ...(folded.length ? { folded } : {}),
    ...(v.week ? { week: v.week } : {}),
  };
}

/** One column's filter with nothing left out, whether or not it narrows anything. */
export function filterOf(filters: ApplyColumnFilter[], column: ApplyColumn) {
  const found = filters.find((f) => f.column === column);
  return { from: null, to: null, text: null, ...found, column, values: found?.values ?? [] };
}

export const isFiltered = (filters: ApplyColumnFilter[], column: ApplyColumn) =>
  filters.some((f) => f.column === column);

/** The filters with one column's changed; one that no longer narrows anything is dropped. */
export function withFilter(
  filters: ApplyColumnFilter[],
  column: ApplyColumn,
  patch: Partial<ApplyColumnFilter>,
): ApplyColumnFilter[] {
  const next = { ...filterOf(filters, column), ...patch };
  const rest = filters.filter((f) => f.column !== column);
  const on = next.values?.length || next.from || next.to || next.text;
  return on ? [...rest, next] : rest;
}

export const addDays = (date: string, days: number) =>
  new Date(Date.parse(`${date}T00:00:00Z`) + days * 86_400_000).toISOString().slice(0, 10);

/* ---------- columns ---------- */

export type Column = {
  id: ApplyColumn;
  label: string;
  /** The grid track, and its least width. */
  width: string;
  least: number;
  extra?: boolean;
  /** What the two ways of sorting are called, up and down. */
  order: [string, string];
  filter: 'choices' | 'date' | 'text';
};

const WORDS: Column['order'] = ['A to Z', 'Z to A'];
const DATES: Column['order'] = ['Oldest first', 'Newest first'];
const AMOUNTS: Column['order'] = ['Lowest first', 'Highest first'];

/** A width in the table's own type size, so that columns grow with the words. */
export const em = (px: number) => `${+(px / 14).toFixed(2)}em`;

const col = (
  id: ApplyColumn,
  label: string,
  least: number,
  order: Column['order'],
  filter: Column['filter'],
  extra = true,
): Column => ({ id, label, width: em(least), least, order, filter, extra });

export const COLUMNS: Column[] = [
  {
    ...col('job', 'Job', 200, ['Company A to Z', 'Company Z to A'], 'choices', false),
    width: `minmax(${em(200)},1.1fr)`,
  },
  col('state', 'State', 140, WORDS, 'choices', false),
  // Near the front, so that a list sorted by it has it in sight.
  col('cost', 'AI cost', 92, AMOUNTS, 'choices'),
  {
    ...col('line', 'What happened', 240, WORDS, 'text', false),
    width: `minmax(${em(240)},1.9fr)`,
  },
  col('added', 'Added', 100, DATES, 'date', false),
  col('updated', 'Updated', 100, DATES, 'date', false),
  col('applied', 'Applied on', 108, DATES, 'date'),
  col('place', 'Place', 108, WORDS, 'choices'),
  col('pay', 'Pay', 120, AMOUNTS, 'choices'),
  col('experience', 'Experience', 120, AMOUNTS, 'choices'),
  col('fit', 'Fit', 86, AMOUNTS, 'choices'),
  col('attempts', 'Attempts', 100, AMOUNTS, 'choices'),
  col('site', 'Site', 130, WORDS, 'choices'),
  col('time', 'Time taken', 112, ['Shortest first', 'Longest first'], 'choices'),
];

/** Less room than Job, State, What happened and a row's button need, and the table is no use. */
export const USEFUL = 744;

export const columnOf = (id: ApplyColumn) => COLUMNS.find((c) => c.id === id)!;

export const COLUMNS_KEY = 'apply:columns';
export const PICKED_KEY = 'apply:picked';
export const list = (draft: string | undefined): string[] => (draft ? draft.split('\n') : []);
export const shownColumns = (draft: string | undefined) => {
  const added = list(draft);
  return COLUMNS.filter((c) => !c.extra || added.includes(c.id));
};
