<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import Field from '../Field.svelte';

  let { host }: { host: BodyHost } = $props();
</script>

<Field {host} id="c-to" draft="mail:new:mail:to" label="To" type="email" placeholder="name@example.com" autocapitalize="off" first />
<Field {host} id="c-subject" draft="mail:new:mail:subject" label="Subject" enterkeyhint="enter" />
<Field {host} id="c-body" draft="mail:new:mail:body" label="Message" rows={5} />
