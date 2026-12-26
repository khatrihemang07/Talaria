import { defineModule } from '../../lib/modules/types';
import { acts, QUERY, type ResumeData } from './adapter';
import Paper from './Paper.svelte';

export const resume = defineModule<ResumeData>({
  id: 'resume',
  icon: 'resume',
  tint: 'resume',
  emptyData: { resumes: [] },
  load: async (query) => (await query(QUERY)) as ResumeData,
  list: (data) => ({
    count: `${data.resumes.length} versions`,
    sections: [
      {
        label: 'Versions',
        rows: data.resumes.map((r) => ({
          id: r.id,
          title: r.name,
          sub: `Edited ${r.edited}, used by ${r.usedBy} applications`,
          meta: r.isDefault ? 'Default' : '',
        })),
      },
    ],
    empty: { title: 'No resume yet', text: 'Add one to use it in applications.' },
  }),
  item(data, id) {
    const r = data.resumes.find((x) => x.id === id);
    if (!r) return null;
    return {
      title: r.name,
      meta: `Edited ${r.edited} · used by ${r.usedBy} applications`,
      name: r.name,
      body: { component: Paper, props: { document: r.document } },
      actions: r.isDefault
        ? [{ label: 'Done', main: true, close: true }]
        : [
            {
              label: 'Use for new applications',
              style: 'primary',
              main: true,
              stays: true,
              act: () => acts.setDefault(r.id),
            },
          ],
      note: r.isDefault ? 'Used for new applications.' : '',
    };
  },
  entries: (data) =>
    data.resumes.map((r) => ({
      id: r.id,
      label: r.name,
      hint: 'Resume version',
      section: 'Resume',
      search: false,
    })),
});
