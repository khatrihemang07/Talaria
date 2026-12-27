<!-- One mail as its job keeps it: who, when, what and the sentence that mattered. Opens in Mail. -->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import type { ApplyMail } from './types';
  import { when } from './words';

  let { mail, host }: { mail: ApplyMail; host: BodyHost } = $props();
</script>

<!-- A stranger's words: shown as text and never as anything else. -->
<button type="button" class="mailrow" onclick={() => host.run({ label: 'Open the mail', open: { module: 'mail', id: mail.thread } })}>
  <span class="who"><b>{mail.sender}</b><span class="quiet2">{when(mail.at, host.screen.now.date)}</span></span>
  <span class="subj">{mail.subject}</span>
  <span class="quote">“{mail.sentence}”</span>
</button>
