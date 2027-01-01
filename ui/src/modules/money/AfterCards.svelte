<!-- What is left of Net balance once the cards are paid, said the same wherever it stands. -->
<script lang="ts">
  import Est from './Est.svelte';
  import { afterCardsSaid } from './format';
  import type { MoneyDayBalance } from './types';

  let { after }: { after: MoneyDayBalance } = $props();
</script>

<Est said={afterCardsSaid(after)} />
