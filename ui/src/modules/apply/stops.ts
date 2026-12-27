/** Drafts that belong to one job. */
export const tellKey = (id: string) => `apply:tell:${id}`;
export const pickKey = (id: string) => `apply:pick:${id}`;
/** Which tab of its page is open. */
export const tabKey = (id: string) => `apply:tab:${id}`;

export const picked = (draft: string | undefined): string[] => (draft ? draft.split('\n') : []);
export const pickedDraft = (ids: string[]) => ids.join('\n') || undefined;
