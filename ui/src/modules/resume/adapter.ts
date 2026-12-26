/** The one place that knows Resume's query and action names and the shape of their results. */
import type { Query } from '../query';
import type { ResumeActs, ResumeDetail, ResumeList, ResumeQueries } from './types';

export type Resume = ResumeDetail;
export type ResumeData = { resumes: Resume[] };

export async function load(query: Query): Promise<ResumeData> {
  const list = (await query('list', null)) as ResumeList;
  const resumes = await Promise.all(
    list.versions.map(
      (v) => query('detail', { id: v.id }) as Promise<ResumeQueries['detail']['result']>,
    ),
  );
  return { resumes };
}

const act = <K extends keyof ResumeActs>(name: K, input: ResumeActs[K]['input']) => ({
  name,
  input,
});

export const acts = {
  setDefault: (id: string) => act('use_for_new', { id }),
};
