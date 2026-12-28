<!-- What the list's Month filter offers: any days, else one of the months. -->
<script lang="ts">
  import type { PanelHost } from '../../lib/modules/types';
  import Choices, { type Choice } from './Choices.svelte';
  import Period from './Period.svelte';

  let {
    from,
    to,
    options,
    value,
    choose,
    between,
    host,
  }: {
    from: string;
    to: string;
    options: Choice[];
    value: string;
    choose: (month: string) => void;
    between: (from: string, to: string) => void;
    host: PanelHost;
  } = $props();

  function show(first: string, last: string) {
    host.close();
    between(first, last);
  }
</script>

<h2 class="tx-choices-title">Month</h2>
<Period {from} {to} max={host.now.date} ondates={show} />
<Choices title="" {options} {value} {choose} {host} />
