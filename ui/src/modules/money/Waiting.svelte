<!-- What waits for the user, in one row however many there are. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import { type MoneyData, stopId } from './adapter';
  import type { MoneyStopKind, MoneyStopRow } from './types';

  let { stops, host }: { stops: MoneyStopRow[]; host: ScreenHost } = $props();

  const ICONS = { password: 'lock', account: 'card', figures: 'warn' } as const;
  const VERBS = { password: 'Enter password', account: 'Look', figures: 'See figures' } as const;
  const SAID: Record<MoneyStopKind, (n: number) => string> = {
    password: (n) => `${n} ${n === 1 ? 'password' : 'passwords'}`,
    account: (n) => `${n} new ${n === 1 ? 'account' : 'accounts'}`,
    figures: (n) => `${n} ${n === 1 ? 'does' : 'do'} not add up`,
  };
  const one = $derived(stops.length === 1 ? stops[0]! : null);
  const summary = $derived(
    (['password', 'account', 'figures'] as const)
      .map((kind) => [kind, stops.filter((s) => s.kind === kind).length] as const)
      .filter(([, n]) => n)
      .map(([kind, n]) => SAID[kind](n))
      .join(', '),
  );
  function open() {
    // Read from the data, not from this row, which goes once nothing waits.
    const screen = host;
    const keys = () =>
      (screen.data<MoneyData>().overview?.stops ?? []).map((s) => stopId(s.id));
    screen.open(stopId(stops[0]!.id), { keys, waiting: 'All statements are in.' });
  }
</script>

<div class="tx-stops">
  <div class="item tx-note surface" data-key="money:{stopId(stops[0]!.id)}" data-list="all">
    <span class="ic warn" aria-hidden="true"><Icon name={one ? ICONS[one.kind] : 'file'} /></span>
    <span class="grow">
      <b>{one ? one.title : `${stops.length} statements need you`}</b>
      <small>{one ? one.detail : summary}</small>
    </span>
    <button type="button" class="btn hit" aria-haspopup="dialog" aria-label={one ? `${VERBS[one.kind]}: ${one.title}, ${one.detail}` : undefined} onclick={open}>
      {one ? VERBS[one.kind] : 'Go through them'}
    </button>
  </div>
</div>
