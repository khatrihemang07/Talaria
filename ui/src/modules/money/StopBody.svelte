<!-- What holds a statement back: a password, an account to accept, or figures that do not add up. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import { useApp } from '../../shell/store.svelte';
  import type { MoneyData } from './adapter';
  import Choose from './Choose.svelte';
  import NotRead from './NotRead.svelte';
  import { dayShort, plural, rupees } from './format';
  import { openStatement, stopKey } from './stops';
  import type { MoneyStop } from './types';

  let { read, id, host }: { read: ItemRead<MoneyStop>; id: string; host: BodyHost } = $props();
  const app = useApp();
  const stop = $derived(read.value);
  /** A password is being tried: the engine says so until it knows. */
  const trying = $derived(!!stop?.trying);
  const gone = $derived(read.state === 'missing');
  const forget = () => {
    for (const name of ['password', 'keep']) host.setDraft(stopKey(id, name), undefined);
  };
  // It opened, and asks something else now: the password has done its work.
  $effect(() => {
    if (stop && !trying && stop.row.kind !== 'password') untrack(forget);
  });
  // A try that has just ended has changed what waits.
  let tried = false;
  $effect(() => {
    if (tried && !trying) void app.refresh();
    tried = trying;
  });
  // No longer a stop, as once it opened or was dealt with elsewhere: on to the next.
  let seen = false;
  $effect(() => {
    if (stop) seen = true;
  });
  $effect(() => {
    // One that was never here says so and stays.
    if (!gone || !seen) return;
    const shown = `money:stop:${untrack(() => id)}`;
    // Not from within the effect: a refresh reads and changes what it would then follow.
    const timer = setTimeout(async () => {
      // A neighbouring page of the dialog only shows what it has.
      if (app.modal.key !== shown) return;
      forget();
      await app.refresh();
      const stops = (app.moduleData('money') as MoneyData).overview?.stops ?? [];
      // Everything else waiting stays, a mail or a job among it.
      const waits = (k: string) =>
        !k.startsWith('money:stop:') || stops.some((s) => `money:stop:${s.id}` === k);
      app.modal.finish(shown, waits);
    });
    return () => clearTimeout(timer);
  });

  let field = $state<HTMLInputElement>();
  // A wrong password leaves the box ready for another try.
  $effect(() => {
    if (read.value?.wrong && field) {
      field.focus();
      field.select();
    }
  });
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!trying && !host.off) host.run(openStatement(id, { get: host.draft, set: host.setDraft }));
  }
  const accounts = $derived(host.screen.data<MoneyData>().overview?.accounts ?? []);
  const draft = (name: string) => host.draft(stopKey(id, name));
  const keep = (name: string, value: string) => host.setDraft(stopKey(id, name), value);
  const KINDS = [
    ['bank', 'Bank account'],
    ['card', 'Card'],
    ['loan', 'Loan'],
  ] as const;
  // The box arrives after the dialog, which has the keyboard by then: hand it on.
  // Never on touch, where it would bring the on-screen keyboard up.
  function ready(box: HTMLElement) {
    if (window.matchMedia?.('(pointer: coarse)').matches) return;
    if (document.activeElement?.contains(box)) box.focus();
  }
</script>

{#if !stop}
  <NotRead {read} />
{:else}
  <div class="tx-stop">
    {#if stop.row.kind === 'password'}
      <form class="tx-password" onsubmit={submit}>
        {#if stop.wrong}<p class="err" data-problem role="alert">That password did not open it.</p>{/if}
        <label for="stop-password">Statement password</label>
        <input id="stop-password" bind:this={field} use:ready class="field" type="password" autocomplete="off" enterkeyhint="go" data-first readonly={trying} value={draft('password') ?? ''} oninput={(e) => keep('password', e.currentTarget.value)} aria-invalid={host.problem?.field === 'stop-password' || stop.wrong || undefined} />
        {#if host.problem?.field === 'stop-password'}<p class="err" data-problem role="alert">{host.problem.message}</p>{/if}
        <p class="sub" role="status">{#if trying}<span class="spin" aria-hidden="true"></span> Opening…{/if}</p>
        <label class="keep">
          <input type="checkbox" checked={draft('keep') !== 'no'} disabled={trying} onchange={(e) => keep('keep', e.currentTarget.checked ? 'yes' : 'no')} />
          <span>Keep it for later files</span>
        </label>
        <p class="sub">It stays in one file on your Mac that only you can read, and is never shown again.</p>
        <!-- What the keyboard's Go presses. -->
        <button type="submit" class="sr" tabindex="-1">Open statement with this password</button>
      </form>
    {:else if stop.row.kind === 'account'}
      <p>{plural(stop.transactions, 'payment')} in this file. Say whose they are.</p>
      {#each stop.accounts as account (account.id)}
        {@const same = draft(`same:${account.id}`) ?? ''}
        {@const kind = draft(`kind:${account.id}`) ?? account.kind}
        {@const here = accounts.filter((a) => a.kind === kind)}
        <fieldset>
          <legend>{account.name}{account.ending ? `, ending ${account.ending}` : ''}</legend>
          {#if !same}
            <label for="stop-name-{account.id}">Name</label>
            <input id="stop-name-{account.id}" class="field" value={draft(`name:${account.id}`) ?? account.name} oninput={(e) => keep(`name:${account.id}`, e.currentTarget.value)} />
          {/if}
          <Choose id="stop-kind-{account.id}" label="Kind" value={kind} options={KINDS.map(([value, label]) => ({ value, label }))} host={host.screen} onchange={(v) => { keep(`same:${account.id}`, ''); keep(`kind:${account.id}`, v); }} />
          {#if here.length}
            <Choose id="stop-same-{account.id}" label="It is this account" value={same} options={[{ value: '', label: 'No, it is new' }, ...here.map((a) => ({ value: a.id, label: a.name }))]} host={host.screen} onchange={(v) => keep(`same:${account.id}`, v)} />
          {/if}
        </fieldset>
      {/each}
    {:else}
      {#each stop.checks as check (check.name)}
        <div class="check-failed">
          <p><b>{check.name}</b></p>
          <p class="sub">{check.text}</p>
          {#if check.printed !== null && check.read !== null}
            <dl>
              <dt>The statement says</dt><dd>{rupees(check.printed, true)}</dd>
              <dt>Its payments add up to</dt><dd>{rupees(check.read, true)}</dd>
              <dt>Difference</dt><dd>{rupees(Math.abs(check.printed - check.read), true)}</dd>
            </dl>
          {/if}
        </div>
      {/each}
      <p class="sub">You can count the {plural(stop.transactions, 'payment')} that were read, or leave the statement out.</p>
    {/if}
    {#if stop.sample.length}
      <details>
        <summary>{stop.sample.length < stop.transactions ? `The first ${stop.sample.length} payments` : 'Its payments'}</summary>
        <ul>
          {#each stop.sample as line, i (i)}
            <li><span>{dayShort(line.date)}</span><span class="grow tx-cut">{line.text}</span><b class:in={!line.out}>{line.out ? '' : '+'}{rupees(line.amount, true)}</b></li>
          {/each}
        </ul>
      </details>
    {/if}
  </div>
{/if}
