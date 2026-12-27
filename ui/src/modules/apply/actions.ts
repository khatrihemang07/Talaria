/** What can be done about a job, the main thing first: the same in its window and on its page. */
import type { Action } from '../../lib/modules/types';
import { type ApplyData, acts } from './adapter';
import { sendAnswers } from './answering';
import { livePanel } from './live';
import { picked, pickKey, tabKey } from './stops';
import type { ApplyJob } from './types';

const DONE: Action = { label: 'Done', main: true, close: true };
const DONE_PLAIN: Action = { label: 'Done', close: true };

export function actionsFor(
  job: ApplyJob,
  draft: (key: string) => string | undefined,
  onEngine: boolean,
  data: ApplyData,
  setDraft: (key: string, value: string | undefined) => void,
  mailOn: boolean,
): { actions: Action[]; drafts: string[] } {
  const { id, stop, company, state, stage, again: stoppedByUser } = job.row;
  const again: Action = { label: 'Try again', act: () => acts.tryAgain(id) };
  const main = (action: Action): Action => ({ ...action, style: 'primary', main: true });
  const openPage: Action = {
    label: 'Open the page',
    stays: true,
    quiet: true,
    act: () => acts.openBrowser(id),
  };
  const canOpen = onEngine && job.pageOpen;
  const dropping: Action = { label: 'Not applying', act: () => acts.notApplying(id) };
  const only = (...actions: Action[]) => ({ actions, drafts: [] as string[] });

  if (stoppedByUser)
    return only(
      main({ label: 'Start again', stays: true, act: () => acts.start([id]) }),
      DONE_PLAIN,
    );
  if (state === 'ready')
    return only(main({ label: 'Start now', stays: true, act: () => acts.start([id]) }), DONE_PLAIN);
  if (state === 'running') return only(main({ label: 'Watch it', panel: livePanel() }), DONE_PLAIN);
  if (state === 'queued') {
    const back: Action = { label: 'Move back to Ready', stays: true, act: () => acts.stop(id) };
    // Only a list in the queue's own order shows that a job is already next.
    const { sort, search, day, filters } = data.input;
    const first = data.list?.rows.find((r) => r.stage === stage && r.state === 'queued');
    if (!sort && !search && !day && !filters && first?.id === id) return only(DONE, back);
    return only(
      main({ label: 'Run next', stays: true, act: () => acts.reorder(id, { first: true }) }),
      back,
    );
  }

  const anyway: Action = {
    label: 'Apply anyway',
    deliberate: true,
    act: () => acts.applyAnyway(id),
  };
  const newest = job.asking ?? (job.row.heard === 'interview' ? job.mails[0] : undefined);
  const openMail: Action | null =
    mailOn && newest
      ? { label: 'Open the mail', open: { module: 'mail', id: newest.thread } }
      : null;
  switch (stop) {
    case null:
      if (job.asking)
        return only(
          main({ label: 'Done', act: () => acts.mailDone(job.asking!.id) }),
          ...(openMail ? [openMail] : []),
        );
      return openMail ? only(main(openMail), DONE_PLAIN) : only(DONE);
    case 'questions': {
      if (!job.open.length) return only(main(again));
      const send = sendAnswers(job.open, { get: draft, set: setDraft });
      return { actions: [send.action], drafts: send.spent };
    }
    case 'review':
      return only(
        main({ label: 'Send application', deliberate: true, act: () => acts.send(id) }),
        {
          label: 'See the answers',
          page: { module: 'apply', id },
          run: () => setDraft(tabKey(id), 'attempts'),
        },
        dropping,
      );
    case 'captcha':
    case 'code':
      // Only the Mac can show the page. Elsewhere there is nothing to do but wait for it.
      if (!onEngine) return only(DONE);
      return canOpen ? only(main(openPage), again) : only(main(again));
    case 'unclear':
      return only(
        main({ label: 'It went through', act: () => acts.markApplied(id) }),
        again,
        ...(canOpen ? [openPage] : []),
      );
    case 'stuck':
      // What to do differently goes in the message box.
      return only(main(again), ...(canOpen ? [openPage] : []));
    case 'pick': {
      const keep = picked(draft(pickKey(id)));
      const count = keep.length;
      const pick: Action = main({
        label: count ? `Apply to ${count === 1 ? '1 job' : `${count} jobs`}` : 'Apply to these',
        errorField: 'apply-pick',
        check: () => (count ? null : { field: 'apply-pick', message: 'Pick at least one.' }),
        act: () => acts.pick(company, keep),
      });
      return { actions: [pick], drafts: [pickKey(id)] };
    }
    case 'trouble':
      return only(main(again), dropping);
    case 'not_eligible':
      return only(main(anyway), DONE_PLAIN);
    case 'already_applied':
      // Only a twin found here can be gone past, not a site that says so itself. The job's line
      // says that this may be a second application.
      return job.same ? only(DONE, anyway) : only(DONE);
    case 'company_limit':
    case 'no_way':
      return only(DONE, again);
    case 'not_applying':
      // Trying again would only stop at its twin once more.
      return job.same
        ? only(DONE, anyway)
        : only(main({ ...again, label: 'Apply after all' }), DONE_PLAIN);
    default:
      return only(DONE);
  }
}
