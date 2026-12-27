<!--
  One mail as its job keeps it: who, when, what and the sentence that mattered. Opens in Mail, and
  is only words while Mail is off.
-->
<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import type { ApplyMail } from './types';
  import { when } from './words';

  let { mail, host }: { mail: ApplyMail; host: BodyHost } = $props();
  const app = useApp();
  const opens = $derived(app.isOn('mail'));
  const open = () => host.run({ label: 'Open the mail', open: { module: 'mail', id: mail.thread } });
</script>

<!-- A stranger's words: shown as text and never as anything else. -->
<svelte:element this={opens ? 'button' : 'div'} type={opens ? 'button' : undefined} role={opens ? 'button' : undefined} class="mailrow" onclick={opens ? open : undefined}>
  <span class="who"><b>{mail.sender}</b><span class="quiet2">{when(mail.at, host.screen.now.date)}</span></span>
  <span class="subj">{mail.subject}</span>
  <span class="quote">“{mail.sentence}”</span>
</svelte:element>
