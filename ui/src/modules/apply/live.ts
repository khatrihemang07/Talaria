/** The live view, as anything can ask for it, and stopping a job from anywhere. */
import type { PanelSpec, ScreenHost } from '../../lib/modules/types';
import { acts, queries } from './adapter';
import Live from './Live.svelte';

export const livePanel = (): PanelSpec => ({ label: 'Live view', kind: 'wide', component: Live });

/**
 * Stop the running job. After its last click the application may already have gone, so that is
 * said first; `clicked` is asked for where it is not already in front of us.
 */
export async function stopJob(host: ScreenHost, id: string, clicked?: boolean): Promise<void> {
  let sent = clicked;
  if (sent === undefined) {
    try {
      const live = await queries.live((name, input) => host.query(name, input));
      sent = live.job?.id === id && live.clicked;
    } catch {
      sent = false;
    }
  }
  const stop = () => {
    const { name, input } = acts.stop(id);
    void host.act(name, input);
  };
  if (!sent) return stop();
  host.confirm(
    'Stop after sending?',
    'The last button has been pressed, so the application may already have gone. It will not be sent again by itself.',
    'Stop it',
    stop,
  );
}
