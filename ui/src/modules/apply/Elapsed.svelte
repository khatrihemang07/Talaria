<!-- How long the running job has taken, counting on from when that was read. -->
<script lang="ts">
  import { clock } from './words';

  let { seconds, readAt }: { seconds: number; readAt: number } = $props();
  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
</script>

<span class="num">{clock(seconds + Math.max(0, Math.floor((now - readAt) / 1000)))}</span>
