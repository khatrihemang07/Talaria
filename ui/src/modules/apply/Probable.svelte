<!-- A mail that may be about this job. Nothing changes until the user says so. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { acts } from './adapter';
  import MailRow from './MailRow.svelte';
  import OtherJob from './OtherJob.svelte';
  import type { ApplyProbable } from './types';

  let { probable, host }: { probable: ApplyProbable; host: BodyHost } = $props();

  function yes() {
    const { name, input } = acts.mailYes(probable.mail.id);
    void host.screen.act(name, input);
  }
  const other = (from: HTMLElement) =>
    host.screen.panel(
      {
        label: 'Which job is it about?',
        kind: 'menu',
        component: OtherJob,
        props: { mail: probable.mail.id, others: probable.others },
      },
      from,
    );
</script>

<section class="maybe" aria-label="Probably about this job">
  <b>Probably about this job</b>
  <MailRow mail={probable.mail} {host} />
  <p class="sub">{probable.why}</p>
  <div class="actions">
    <button type="button" class="btn" disabled={host.off} onclick={yes}>Yes</button>
    <button type="button" class="btn plain" aria-haspopup="dialog" disabled={host.off} onclick={(e) => other(e.currentTarget)}>Another job</button>
  </div>
</section>
