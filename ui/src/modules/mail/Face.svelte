<!--
  Who sent it: the sender's own icon where there is one, else initials. Only people are round;
  anyone else is a quiet rounded square.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { askFace, faceOf } from './faces.svelte';

  let {
    who,
    domain = '',
    size = 28,
    person = false,
    host,
  }: { who: string; domain?: string; size?: number; person?: boolean; host?: ScreenHost } = $props();

  $effect(() => {
    const of = domain;
    untrack(() => host && askFace(host, of));
  });
  const picture = $derived(faceOf(domain));
  const initials = $derived.by(() => {
    const words = who.split(',')[0]!.trim().split(/\s+/);
    const last = words.length > 1 ? words[words.length - 1]! : '';
    // Two letters do not fit in the smallest marks.
    const second = size < 24 ? '' : ([...last][0] ?? '');
    return `${[...(words[0] ?? '')][0] ?? ''}${second}`.toUpperCase();
  });
  /** The same colour for the same sender. */
  const tone = $derived([...who].reduce((n, c) => (n * 31 + c.codePointAt(0)!) % 997, 0) % 5);
</script>

{#if picture}
  <img class="face logo" src={picture} alt="" style="--fz:{size}px" />
{:else}
  <span class="face {person ? `person tone${tone}` : 'firm'}" aria-hidden="true" style="--fz:{size}px">{initials}</span>
{/if}
