<!-- What is left of Net balance once the cards are paid, said the same wherever it stands. -->
<script lang="ts">
  import Est from './Est.svelte';
  import { afterCardsSaid, signed } from './format';
  import type { MoneyDayBalance } from './types';

  /** `bare` leaves out the word on what it is. */
  let { after, bare = false }: { after: MoneyDayBalance; bare?: boolean } = $props();
</script>

<Est said={bare ? `After cards ${signed(after)}` : afterCardsSaid(after)} />
