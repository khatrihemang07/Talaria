<!-- What the list is narrowed to, a chip each. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { IconName } from '../../lib/design/icons';
  import type { ScreenHost } from '../../lib/modules/types';
  import { tick } from 'svelte';
  import type { MoneyData } from './adapter';
  import Choices, { type Choice } from './Choices.svelte';
  import { dayBrief, monthFull, monthName } from './format';
  import Months from './Months.svelte';
  import Tile from './Tile.svelte';
  import type { MoneyDirection } from './types';
  import type { View } from './view';

  let { host, view }: { host: ScreenHost; view: View } = $props();
  const overview = $derived(host.data<MoneyData>().overview);
  const categories = $derived(overview?.categories ?? []);
  const month = $derived(view.tmonth ?? overview?.month?.month ?? '');
  /** Days in place of a month. A search is of everything, whatever they are. */
  const dated = $derived(!view.search && !!(view.tfrom || view.tto));
  const dates = $derived.by(() => {
    const [from, to] = [view.tfrom, view.tto].map((d) => d && dayBrief(d, host.now.date));
    if (from && to) return from === to ? from : `${from} to ${to}`;
    return from ? `From ${from}` : `Up to ${to}`;
  });
  const category = $derived(categories.find((c) => c.id === view.category));
  const account = $derived(overview?.accounts.find((a) => a.id === view.account));

  type Chip = {
    key: string;
    title: string;
    label: string;
    icon: IconName;
    value: string;
    on: boolean;
    options: () => Choice[];
    choose: (value: string) => void;
    clear?: () => void;
    /** Only says how things stand: nothing to choose just now. */
    still?: boolean;
    /** Its own menu, where one of a few is not all it offers. */
    menu?: (anchor: HTMLElement) => void;
  };

  const months = (): Choice[] => [
    { value: '', label: 'All months' },
    ...(overview?.months ?? []).map((m) => ({ value: m, label: monthFull(m) })),
  ];
  const chooseMonth = (tmonth: string) =>
    host.setView({ tmonth, tfrom: undefined, tto: undefined });
  const chooseDays = (from: string, to: string) =>
    host.setView({ tmonth: '', tfrom: from || undefined, tto: to || undefined });
  function monthMenu(anchor: HTMLElement) {
    const props = {
      from: view.tfrom ?? '',
      to: view.tto ?? '',
      options: months(),
      // With days asked for, no month is the one chosen.
      value: dated ? 'days' : month,
      choose: chooseMonth,
      between: chooseDays,
    };
    host.panel({ kind: 'menu', label: 'Month', component: Months, props }, anchor);
  }

  const chips = $derived<Chip[]>([
    {
      key: 'month',
      title: 'Month',
      label: dated ? dates : view.search || !month ? 'All months' : monthName(month),
      icon: 'calendar',
      value: month,
      on: dated || (!view.search && !!month),
      // A search is of every month.
      still: !!view.search,
      options: months,
      choose: chooseMonth,
      menu: monthMenu,
      // Back to the month on Overview.
      clear: dated
        ? () => host.setView({ tmonth: undefined, tfrom: undefined, tto: undefined })
        : undefined,
    },
    {
      key: 'category',
      title: 'Category',
      label: category?.name ?? 'Category',
      icon: 'tag',
      value: view.category ?? '',
      on: !!view.category,
      options: () => [
        { value: '', label: 'All categories' },
        ...categories.map((c) => ({ value: c.id, label: c.name, category: c.id })),
      ],
      choose: (value) => host.setView({ category: value || undefined }),
      clear: () => host.setView({ category: undefined }),
    },
    {
      key: 'account',
      title: 'Account',
      label: account?.name ?? 'Account',
      icon: 'card',
      value: view.account ?? '',
      on: !!view.account,
      options: () => [
        { value: '', label: 'All accounts' },
        ...(overview?.accounts ?? []).map((a) => ({ value: a.id, label: a.name })),
      ],
      choose: (value) => host.setView({ account: value || undefined }),
      clear: () => host.setView({ account: undefined }),
    },
    {
      key: 'direction',
      title: 'In and out',
      label: view.direction === 'in' ? 'Money in' : view.direction === 'out' ? 'Money out' : 'In and out',
      icon: 'swap',
      value: view.direction ?? '',
      on: !!view.direction,
      options: () => [
        { value: '', label: 'In and out' },
        { value: 'out', label: 'Money out' },
        { value: 'in', label: 'Money in' },
      ],
      choose: (value) => host.setView({ direction: (value || undefined) as MoneyDirection | undefined }),
      clear: () => host.setView({ direction: undefined }),
    },
  ]);

  let group = $state<HTMLElement>();
  // The cross goes with what it removed: the filter's own button takes the keyboard.
  async function remove(chip: Chip) {
    chip.clear?.();
    await tick();
    group?.querySelector<HTMLElement>(`[data-chip="${chip.key}"]`)?.focus();
  }

  function show(chip: Chip, anchor: HTMLElement) {
    if (chip.menu) return chip.menu(anchor);
    const props = {
      title: chip.title,
      options: chip.options(),
      value: chip.value,
      choose: chip.choose,
    };
    host.panel({ kind: 'menu', label: chip.title, component: Choices, props }, anchor);
  }
</script>

<div class="tx-filters" role="group" aria-label="Filters" bind:this={group}>
  {#each chips as chip (chip.key)}
    <span class="wrap" class:on={chip.on}>
      {#if chip.still}
        <span class="tx-chip"><Icon name={chip.icon} /><span>{chip.label}</span></span>
      {:else}
        <button type="button" class="tx-chip" aria-haspopup="dialog" data-chip={chip.key} onclick={(e) => show(chip, e.currentTarget)}>
          {#if chip.key === 'category' && category}<Tile {categories} id={category.id} small />{:else}<Icon name={chip.icon} />{/if}
          <span>{chip.label}</span>
          <Icon name="down" />
        </button>
      {/if}
      {#if chip.on && chip.clear}
        <button type="button" class="tx-x" aria-label="Remove filter {chip.label}" onclick={() => remove(chip)}><Icon name="close" /></button>
      {/if}
    </span>
  {/each}
  {#if view.payee}
    <span class="wrap on">
      <span class="tx-chip"><Icon name="people" /><span>{view.payeeName ?? 'One payee'}</span></span>
      <button type="button" class="tx-x" aria-label="Remove filter {view.payeeName ?? 'One payee'}" onclick={() => host.setView({ payee: undefined, payeeName: undefined })}><Icon name="close" /></button>
    </span>
  {/if}
</div>
