/** The one place that knows Auto Apply's query and action names and the shape of their results. */
import type { Query } from '../query';
import type {
  Application,
  ApplicationDetail,
  ApplyActs,
  ApplyList,
  ApplyQueries,
  Status,
} from './types';

export type { Application, ApplicationDetail, Status };
export type ApplyData = { sent: number; applications: (Application | ApplicationDetail)[] };

export const STAGES: { status: Status; label: string }[] = [
  { status: 'needs_approval', label: 'Needs approval' },
  { status: 'interview', label: 'Interview' },
  { status: 'in_review', label: 'In review' },
  { status: 'applied', label: 'Applied' },
  { status: 'skipped', label: 'Skipped' },
];
export const labelOf = (status: Status) => STAGES.find((s) => s.status === status)!.label;

const ask = <K extends keyof ApplyQueries>(
  query: Query,
  name: K,
  input: ApplyQueries[K]['input'],
) => query(name, input) as Promise<ApplyQueries[K]['result']>;

/** Only a prepared application has reasons and a cover note to read. */
export async function load(query: Query): Promise<ApplyData> {
  const list: ApplyList = await ask(query, 'list', {});
  const applications = await Promise.all(
    list.applications.map((a) =>
      a.status === 'needs_approval' ? ask(query, 'detail', { id: a.id }) : a,
    ),
  );
  return { sent: list.sent, applications };
}

const act = <K extends keyof ApplyActs>(name: K, input: ApplyActs[K]['input']) => ({ name, input });

export const acts = {
  approve: (id: string, note: string) => act('approve', { id, note }),
  skip: (id: string) => act('skip', { id }),
  findRole: (role: string) => act('find', { role }),
};
