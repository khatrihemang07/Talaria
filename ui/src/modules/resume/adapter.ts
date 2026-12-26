/** The one place that knows Resume's query and action names and their JSON. */
export type Resume = {
  id: string;
  name: string;
  edited: string;
  usedBy: number;
  isDefault: boolean;
  document: { name: string; headline: string; summary: string; experience: string; skills: string };
};
export type ResumeData = { resumes: Resume[] };

export const QUERY = 'list';
export const acts = {
  setDefault: (id: string) => ({ name: 'set_default', input: { id } }),
};
