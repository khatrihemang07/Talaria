/** The drawing of the resume made for a job, as the address of a picture: never put in as markup. */
import type { Query } from '../query';
import { queries } from './adapter';

export const RESUME_TITLE = 'Resume for this job';

export async function resumePicture(query: Query, id: string): Promise<string> {
  const { svg } = await queries.resumeDrawing(query, id);
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}
