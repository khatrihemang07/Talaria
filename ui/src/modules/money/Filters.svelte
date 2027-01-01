<!-- What the list is narrowed to, a chip each. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { IconName } from '../../lib/design/icons';
  import type { ScreenHost } from '../../lib/modules/types';
  import { tick } from 'svelte';
  import type { MoneyData } from './adapter';
  import Choices, { type Choice } from './Choices.svelte';
  import DatePick from './DatePick.svelte';
  import { dayBrief } from './format';
  import Tile from './Tile.svelte';
  import type { MoneyDirection } from './types';
  import type { View } from './view';

  let { host, view }: { host: ScreenHost; view: View } = $props();
  const overview = $derived(host.data<MoneyData>().overview);
  const categories = $derived(overview?.categories ?? []);
  const dated = $derived(!!(view.tfrom || view.tto));
  const dates = $derived.by(() => {
    const [from, to] = [view.tfrom, view.tto].map((d) => d && dayBrief(d, host.now.date));
    if (from && to) return from === to ? from : `${from} to ${to}`;
    return from ? `From ${from}` : to ? `Up to ${to}` : 'Dates';
  });
  const category = $derived(categories.find((c) => c.id === view.category));
  const account = $derived(overview?.accounts.find((a) => a.id === view.account));

  /** A choice starts the list at its newest again. */
  const narrow = (what: Partial<View>) => host.setView({ ...what, at: undefined, up: undefined });
  const chooseDays = (from: string, to: string) =>
    narrow({ tfrom: from || undefined, tto: to || undefined });

  /** Every account, those of a group beneath it. */
  function accounts(): Choice[] {
    const out: Choice[] = [{ value: '', label: 'All accounts' }];
    const groups = overview?.groups ?? [];
    for (const a of overview?.accounts ?? []) {
      const group = groups.find((g) => g.accounts.includes(a.id));
      if (!group) out.push({ value: a.id, label: a.name });
      else if (!out.some((o) => o.value === group.id)) {
        out.push({ value: group.id, label: group.name });
        for (const other of overview!.accounts)
          if (group.accounts.includes(other.id))
            out.push({ value: other.id, label: other.name, under: true });
      }
    }
    return out;
  }
  const accountName = $derived(
    accounts().find((o) => o.value && o.value === view.account)?.label,
  );

  type Chip = {
    key: string;
    title: string;
    label: string;
    icon: IconName;
    value: string;
    on: boolean;
    options: () => Choice[];
    choose: (value: string) => void;
    clear: () => void;
  };

  /** The days are chosen on the screen, not in a menu: their columns open one, which would
      take its place. */
  let dating = $state(false);
  let datesBox = $state<HTMLElement>();
  function outside(e: PointerEvent) {
    const at = e.target as Element;
    if (dating && !host.covered && !datesBox?.contains(at) && !at.closest?.('[data-chip="dates"]'))
      dating = false;
  }
  function datesKeys(e: KeyboardEvent) {
    // A field puts itself back first, which it says by preventing this.
    if (e.key !== 'Escape' || e.defaultPrevented) return;
    e.preventDefault();
    e.stopPropagation();
    dating = false;
    group?.querySelector<HTMLElement>('[data-chip="dates"]')?.focus();
  }

  const chips = $derived<Chip[]>([
    {
      key: 'dates',
      title: 'Dates',
      label: dates,
      icon: 'calendar',
      value: '',
      on: dated,
      options: () => [],
      choose: () => {},
      clear: () => chooseDays('', ''),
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
        // A category takes its subcategories with it, which stand under it.
        ...categories.map((c) => ({ value: c.id, label: c.name, category: c.id, under: !!c.parent })),
      ],
      choose: (value) => narrow({ category: value || undefined }),
      clear: () => narrow({ category: undefined }),
    },
    // An account's own page is of that account.
    ...(view.place === 'accounts'
      ? []
      : [
          {
            key: 'account',
            title: 'Account',
            label: accountName ?? 'Account',
            icon: 'card' as const,
            value: view.account ?? '',
            on: !!view.account,
            options: accounts,
            choose: (value: string) => narrow({ account: value || undefined }),
            clear: () => narrow({ account: undefined }),
          },
        ]),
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
      choose: (value) => narrow({ direction: (value || undefined) as MoneyDirection | undefined }),
      clear: () => narrow({ direction: undefined }),
    },
  ]);

  let group = $state<HTMLElement>();
  // The cross goes with what it removed: the filter's own button takes the keyboard.
  async function remove(chip: Chip) {
    chip.clear();
    await tick();
    group?.querySelector<HTMLElement>(`[data-chip="${chip.key}"]`)?.focus();
  }

  function show(chip: Chip, anchor: HTMLElement) {
    if (chip.key === 'dates') return void (dating = !dating);
    const props = {
      title: chip.title,
      options: chip.options(),
      value: chip.value,
      choose: chip.choose,
    };
    host.panel({ kind: 'menu', label: chip.title, component: Choices, props }, anchor);
  }
</script>

<svelte:window onpointerdown={outside} />

<div class="tx-filters" role="group" aria-label="Filters" bind:this={group}>
  {#each chips as chip (chip.key)}
    <span class="wrap" class:on={chip.on}>
      <button type="button" class="tx-chip" aria-haspopup="dialog" aria-expanded={chip.key === 'dates' ? dating : undefined} data-chip={chip.key} onclick={(e) => show(chip, e.currentTarget)}>
        {#if chip.key === 'category' && category}<Tile {categories} id={category.id} small />{:else}<Icon name={chip.icon} />{/if}
        <span>{chip.label}</span>
        <Icon name="down" />
      </button>
      {#if chip.on}
        <button type="button" class="tx-x" aria-label="Remove filter {chip.label}" onclick={() => remove(chip)}><Icon name="close" /></button>
      {/if}
    </span>
  {/each}
  {#if view.payee}
    <span class="wrap on">
      <span class="tx-chip"><Icon name="people" /><span>{view.payeeName ?? 'One payee'}</span></span>
      <button type="button" class="tx-x" aria-label="Remove filter {view.payeeName ?? 'One payee'}" onclick={() => narrow({ payee: undefined, payeeName: undefined })}><Icon name="close" /></button>
    </span>
  {/if}
</div>
{#if dating}
  <div class="tx-datespop" role="dialog" tabindex="-1" aria-label="Dates" bind:this={datesBox} onkeydown={datesKeys}>
    <DatePick from={view.tfrom ?? ''} to={view.tto ?? ''} max={host.now.date} {host} onchange={chooseDays} />
  </div>
{/if}
