<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import Field from '../Field.svelte';

  /** `unable`: why nothing can be sent, if so. */
  let { host, unable = '' }: { host: BodyHost; unable?: string } = $props();
</script>

{#if unable}
  <p class="sub" role="status">{unable}</p>
{:else}
  <Field {host} id="c-to" draft="mail:new:mail:to" label="To" inputmode="email" placeholder="name@example.com, other@example.com" autocapitalize="off" first />
  <Field {host} id="c-subject" draft="mail:new:mail:subject" label="Subject" enterkeyhint="enter" />
  <Field {host} id="c-body" draft="mail:new:mail:body" label="Message" rows={5} />
{/if}
