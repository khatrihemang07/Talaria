<!--
  One item as a row, in the form its place gives it. It only shows: what is pressed on it is the
  list's to say, and without `onpress` nothing on it can be pressed.
-->
<script module lang="ts">
  export type Form = 'line' | 'todo' | 'bill' | 'due' | 'pay' | 'code' | 'order' | 'coming' | 'app';
  /** The one thing a row offers. */
  export type Verb = { label: string; aria?: string; code?: boolean; run: () => void };
</script>

<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { ScreenHost } from '../../lib/modules/types';
  import type { Item } from './adapter';
  import Face from './Face.svelte';
  import { capital, dueTone, factOf, rowWhen, stateTone, stepDay } from './format';

  let {
    item,
    form = 'line',
    host,
    today = host?.now.date ?? item.at.slice(0, 10),
    selected = false,
    open = false,
    picked = false,
    selecting = false,
    verb,
    onpress,
    onpick,
    ondrag,
    tools,
  }: {
    item: Item;
    form?: Form;
    /** For the sender's icon. */
    host?: ScreenHost;
    today?: string;
    selected?: boolean;
    open?: boolean;
    picked?: boolean;
    selecting?: boolean;
    verb?: Verb | null;
    onpress?: (event: MouseEvent) => void;
    onpick?: (event: MouseEvent) => void;
    ondrag?: (event: DragEvent) => void;
    tools?: { archive?: () => void; move(): void; star(): void; off: boolean };
  } = $props();

  const phone = $derived(host?.phone ?? false);
  const when = $derived(rowWhen(item.at, today));
  const tone = $derived(dueTone(item, today));
  const say = $derived(item.need?.say ?? '');
  const note = $derived(
    item.need ? item.need.say : item.dropped ? 'Not doing it' : item.done ? (form === 'bill' || form === 'due' ? 'Paid' : 'Done') : '',
  );
  const state = $derived(capital(item.state));
  const stands = $derived(stateTone(item));
  const reached = $derived(item.steps?.filter((s) => s.done).length ?? 0);
  const two = $derived(form === 'todo' || form === 'bill' || form === 'code');
  const size = $derived(phone ? 38 : two || form === 'due' ? 30 : 24);
  const big = $derived(form === 'order' || form === 'coming');
  const title = $derived(factOf(item, /^job title$/i) ?? item.headline);
  /** What an order's card says below its steps; a code has its button. */
  const facts = $derived(item.facts.filter(([name]) => !/code|password|otp/i.test(name)).slice(0, 3));
  /** On a phone a row is a column: who, what, more of it, and under that the verb. */
  const tall = $derived(phone && !big && form !== 'due');
  const under = $derived(tall && form !== 'line' && form !== 'pay' && !!(verb || (say && say !== item.headline)));
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="f-row {form}"
  class:f-tall={two}
  class:unread={item.unread}
  class:is-sel={selected}
  class:open
  class:picked
  data-row={item.id}
  draggable={ondrag ? 'true' : undefined}
  ondragstart={ondrag}
>
  {#if item.unread}<i class="f-dot" aria-hidden="true"></i>{/if}
  {#if !big}
    {#if onpick}
      <button type="button" class="f-pick" aria-label="{picked ? 'Unpick' : 'Pick'} {item.headline}" aria-pressed={picked} tabindex={phone ? undefined : -1} onclick={onpick}>
        {#if picked || (selecting && !phone)}
          <span class="f-check" class:on={picked}>{#if picked}<Icon name="check" />{/if}</span>
        {:else}<Face who={item.who} domain={item.domain} person={item.person} {size} {host} />{/if}
      </button>
    {:else}
      <span class="f-pick"><Face who={item.who} domain={item.domain} person={item.person} {size} {host} /></span>
    {/if}
  {/if}
  <div class="f-col">
  <svelte:element
    this={onpress ? 'button' : 'div'}
    type={onpress ? 'button' : undefined}
    class="f-hit"
    data-item={onpress ? item.id : undefined}
    aria-current={open ? 'true' : undefined}
    onclick={onpress}
  >
    {#if item.unread}<span class="sr">Unread. </span>{/if}
    {#if tall}
      <span class="f-l1">
        <span class="f-who">{item.who}{#if item.count > 1} <span class="f-num">{item.count}</span>{/if}</span>
        {#if item.unsent}<span class="f-flag">Not sent</span>{/if}
        {#if item.starred}<span class="f-mark star" title="Starred"><Icon name="star" /><span class="sr">Starred.</span></span>{/if}
        {#if item.files}<span class="f-mark" title="Has files"><Icon name="clip" /><span class="sr">Has files.</span></span>{/if}
        {#if form === 'app'}<span class="f-word {stands}">{state}</span>
        {:else if form === 'pay' || form === 'bill'}<span class="f-amt">{item.amount ?? ''}</span>
        {:else}<span class="f-when">{when}</span>{/if}
      </span>
      {#if form === 'pay'}
        <span class="f-det">{when}</span>
      {:else}
        <span class="f-head">{form === 'app' ? title : item.headline}</span>
        {#if form === 'code'}{#if item.code && !host?.off}<span class="f-amt">{item.code}</span>{/if}
        {:else if item.detail}<span class="f-det">{item.detail}</span>{/if}
        {#if form === 'app' && item.steps}
          <span class="f-prog {stands}" aria-hidden="true">{#each item.steps as step, i (i)}<i class:on={i < reached}></i>{/each}</span>
        {/if}
      {/if}
    {:else if big}
      <span class="f-ohead">
        <Face who={item.who} domain={item.domain} person={item.person} size={form === 'coming' ? 56 : phone ? 38 : 44} {host} />
        <span class="f-otext">
          <b>{item.headline}</b>
          <span>{item.detail}</span>
          <small>{item.who}{' · '}{when}{#if state}{' · '}{state}{/if}</small>
        </span>
      </span>
      {#if item.steps}
        <span class="f-osteps {stands}" role="img" aria-label="{state}. {item.steps.map((s) => `${s.name} ${s.done ? 'done' : 'to come'} ${stepDay(s.at)}`).join(', ')}">
          {#each item.steps as step, i (i)}<span class:done={step.done}><b>{step.name}</b><small>{stepDay(step.at)}</small></span>{/each}
        </span>
      {/if}
    {:else if form === 'due'}
      <span class="f-two"><span class="f-head">{item.who}</span><span class="f-det f-due {tone}">{note}</span></span>
      <span class="f-amt">{item.amount ?? ''}</span>
    {:else if form === 'pay'}
      <span class="f-who">{item.who}</span>
      <span class="f-when">{when}</span>
      <span class="f-amt">{item.amount ?? ''}</span>
    {:else if form === 'app'}
      <span class="f-who">{item.who}</span>
      <span class="f-what"><span class="f-det">{title}</span></span>
      {#if item.steps}
        <span class="f-prog {stands}" aria-hidden="true">{#each item.steps as step, i (i)}<i class:on={i < reached}></i>{/each}</span>
      {/if}
      <span class="f-word {stands}">{state}</span>
    {:else if two}
      <span class="f-two">
        <span class="f-head">{item.headline}</span>
        <span class="f-det"><span class="f-lead"><span class="f-from">{item.who}</span>{#if item.unsent}{' · '}<b class="bad">Not sent</b>{/if}{#if say && say !== item.headline}<span class="f-inline">{' · '}<b class={tone}>{say}</b></span>{/if}</span>{#if item.detail}<span class="f-rest">{'\u00a0· '}{item.detail}</span>{/if}</span>
      </span>
      {#if form === 'code'}
        {#if item.code && !host?.off}<span class="f-amt">{item.code}</span>{/if}
        <span class="f-when">{when}</span>
      {:else if form === 'bill'}
        <span class="f-due {item.need ? tone : 'calm'}">{note}</span>
        <span class="f-amt">{item.amount ?? ''}</span>
      {:else if note}
        <span class="f-due {tone}">{note === item.headline ? when : note}</span>
      {/if}
    {:else}
      <span class="f-who">{item.who}{#if item.count > 1} <span class="f-num">{item.count}</span>{/if}</span>
      <span class="f-what"><span class="f-head">{item.headline}</span><span class="f-det f-rest">{item.detail}</span></span>
      {#if item.unsent}<span class="f-flag">Not sent</span>{/if}
      {#if item.starred}<span class="f-mark star" title="Starred"><Icon name="star" /><span class="sr">Starred.</span></span>{/if}
      {#if item.files}<span class="f-mark" title="Has files"><Icon name="clip" /><span class="sr">Has files.</span></span>{/if}
      <span class="f-when">{when}</span>
    {/if}
  </svelte:element>
  {#if under}
    <div class="f-under">
      {#if verb}
        <button type="button" class="f-verb" data-f="verb-{item.id}" aria-label={verb.aria} disabled={!verb.code && host?.off} onclick={verb.run}>
          {#if verb.code}<Icon name="copy" />{/if}<span>{verb.label}</span>
        </button>
      {/if}
      {#if say && say !== item.headline}<span class="f-due {tone}">{say}</span>{/if}
    </div>
  {/if}
  </div>
  {#if form === 'coming' && (facts.length || (item.code && !host?.off && verb))}
    <div class="f-ofoot">
      <dl>{#each facts as [label, value], i (i)}<div><dt>{label}</dt><dd>{value}</dd></div>{/each}</dl>
      {#if item.code && !host?.off && verb}<button type="button" class="f-verb" data-f="verb-{item.id}" onclick={verb.run}><Icon name="copy" /><span>Copy door code</span></button>{/if}
    </div>
  {:else if verb && !big && !tall}
    <span class="f-slot">
      <button type="button" class="f-verb" data-f="verb-{item.id}" aria-label={verb.aria} disabled={!verb.code && host?.off} onclick={verb.run}>
        {#if verb.code}<Icon name="copy" />{/if}<span>{verb.label}</span>
      </button>
    </span>
  {/if}
  {#if tools && !phone && !verb && !big}
    <span class="f-tools">
      {#if tools.archive}<button type="button" class="ibtn" aria-label="Archive" title="Archive" tabindex="-1" disabled={tools.off} onclick={tools.archive}><Icon name="archive" /></button>{/if}
      <button type="button" class="ibtn" aria-label="Move" title="Move" tabindex="-1" disabled={tools.off} onclick={tools.move}><Icon name="folder" /></button>
      <button type="button" class="ibtn" aria-label={item.starred ? 'Remove star' : 'Star'} title={item.starred ? 'Remove star' : 'Star'} aria-pressed={item.starred} tabindex="-1" disabled={tools.off} onclick={tools.star}><Icon name="star" /></button>
    </span>
  {/if}
</div>

<style>
  /* One line that wraps out of sight: what would show less than a dozen characters is left out. */
  :global(.fmail:not(.phone) .f-two > .f-det),
  :global(.fmail:not(.phone) .f-what) {
    display: flex;
    flex-wrap: wrap;
    width: 100%;
    height: 1.45em;
    overflow: hidden;
  }
  :global(.fmail:not(.phone) .f-lead),
  :global(.fmail:not(.phone) .f-what > .f-head) {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  :global(.fmail:not(.phone) .f-rest) {
    flex: 1 1 12ch;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  /* A payment's row is who and how much: the name has the room. */
  :global(.fmail:not(.phone) .f-row.pay .f-who) {
    flex: 1;
    width: auto;
  }
  /* The panel's scroller keeps its bar's room, so a mail made smaller does not change its width. */
  :global(.fmail .f-pscroll) {
    scrollbar-gutter: stable;
  }
</style>
