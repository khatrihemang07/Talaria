<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import Field from '../Field.svelte';

  /** `unable`: why nothing can be sent, if so. */
  let { host, unable = '' }: { host: BodyHost; unable?: string } = $props();
  // What was being written is where typing goes on; a new mail starts at who it is for.
  const begun = untrack(() => !!host.draft('mail:new:mail:body')?.trim());
</script>

{#if unable}
  <p class="sub" role="status">{unable}</p>
{:else}
  <Field {host} id="c-to" draft="mail:new:mail:to" label="To" inputmode="email" placeholder="name@example.com, other@example.com" autocapitalize="off" first={!begun} />
  <Field {host} id="c-subject" draft="mail:new:mail:subject" label="Subject" enterkeyhint="enter" />
  <Field {host} id="c-body" draft="mail:new:mail:body" label="Message" rows={5} first={begun} />
{/if}
