/** The one place that knows Auto Apply's query and action names and their JSON. */
export type Status = 'Needs approval' | 'Interview' | 'In review' | 'Applied' | 'Skipped';
export type Application = {
  id: string;
  role: string;
  company: string;
  place: string;
  status: Status;
  at: string;
  /** Present while the application is prepared and waiting. */
  match: string[] | null;
  gap: string | null;
  note: string | null;
  /** The mail that goes with it, such as an interview invitation. */
  messageId: string | null;
};
export type ApplyData = { resume: string; applications: Application[] };

export const QUERY = 'list';
export const acts = {
  approve: (id: string, note: string) => ({ name: 'approve', input: { id, note } }),
  skip: (id: string) => ({ name: 'skip', input: { id } }),
  findRole: (role: string) => ({ name: 'find_role', input: { role } }),
};
