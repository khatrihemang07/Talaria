import { defineModule } from '../../lib/modules/types';
import { acts, load, type ResumeData } from './adapter';
import Paper from './Paper.svelte';
import { CONTRACT } from './types';

export const resume = defineModule<ResumeData>({
  id: 'resume',
  contract: CONTRACT,
  icon: 'resume',
  tint: 'resume',
  emptyData: { resumes: [] },
  load,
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
      body: { component: Paper, props: { paper: r.paper } },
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
