<script lang="ts">
  import type { BodyHost } from '../../lib/modules/types';
  import Field from '../Field.svelte';
  import Categories from './Categories.svelte';

  let { categories, host }: { categories: string[]; host: BodyHost } = $props();
  const KEY = 'money:new:payment:category';
</script>

<Field {host} id="c-payee" draft="money:new:payment:payee" label="Paid to" autocapitalize="words" first />
<Field {host} id="c-amount" draft="money:new:payment:amount" label="Amount" inputmode="decimal" placeholder="0.00" enterkeyhint="done" />
<div>
  <span class="label">Category</span>
  <Categories
    {categories}
    current={host.draft(KEY) ?? null}
    onpick={(c) => {
      host.setDraft(KEY, c);
      host.clearProblem();
    }}
  />
</div>
