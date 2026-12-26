/** Drafts that belong to one job's stop. */
export const tellKey = (id: string) => `apply:tell:${id}`;
export const pickKey = (id: string) => `apply:pick:${id}`;

export const picked = (draft: string | undefined): string[] => (draft ? draft.split('\n') : []);
export const pickedDraft = (ids: string[]) => ids.join('\n') || undefined;
