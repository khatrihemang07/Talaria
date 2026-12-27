<!-- What holds a statement back: a password, an account to accept, or figures that do not add up. -->
<script lang="ts">
  import type { BodyHost, ItemRead } from '../../lib/modules/types';
  import type { MoneyData } from './adapter';
  import { dayShort, plural, rupees } from './format';
  import { stopKey } from './stops';
  import type { MoneyStop } from './types';

  let { read, host }: { read: ItemRead<MoneyStop>; host: BodyHost } = $props();
  const stop = $derived(read.value);
  const id = $derived(stop?.row.id ?? '');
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
  <p class="quiet" role="status">{read.state === 'offline' ? 'That is not in the saved copy.' : (read.reason ?? 'Reading')}</p>
{:else}
  <div class="tx-stop">
    {#if stop.row.kind === 'password'}
      {#if stop.wrong}<p class="err" data-problem role="alert">That password did not open it.</p>{/if}
      <label for="stop-password">Statement password</label>
      <input id="stop-password" use:ready class="field" type="password" autocomplete="off" data-first value={draft('password') ?? ''} oninput={(e) => keep('password', e.currentTarget.value)} aria-invalid={host.problem?.field === 'stop-password' || undefined} />
      {#if host.problem?.field === 'stop-password'}<p class="err" data-problem role="alert">{host.problem.message}</p>{/if}
      <label class="keep">
        <input type="checkbox" checked={draft('keep') !== 'no'} onchange={(e) => keep('keep', e.currentTarget.checked ? 'yes' : 'no')} />
        <span>Keep it for later files</span>
      </label>
      <p class="sub">It stays in one file on your Mac that only you can read, and is never shown again.</p>
    {:else if stop.row.kind === 'account'}
      <p>{plural(stop.transactions, 'payment')} in this file. Say whose they are.</p>
      {#each stop.accounts as account (account.id)}
        {@const same = draft(`same:${account.id}`) ?? ''}
        <fieldset>
          <legend>{account.name}{account.ending ? `, ending ${account.ending}` : ''}</legend>
          {#if !same}
            <label for="stop-name-{account.id}">Name</label>
            <input id="stop-name-{account.id}" class="field" value={draft(`name:${account.id}`) ?? account.name} oninput={(e) => keep(`name:${account.id}`, e.currentTarget.value)} />
            <label for="stop-kind-{account.id}">Kind</label>
            <select id="stop-kind-{account.id}" class="field" value={draft(`kind:${account.id}`) ?? account.kind} onchange={(e) => keep(`kind:${account.id}`, e.currentTarget.value)}>
              {#each KINDS as [value, label] (value)}<option {value}>{label}</option>{/each}
            </select>
          {/if}
          {#if accounts.length}
            <label for="stop-same-{account.id}">Is it one already here?</label>
            <select id="stop-same-{account.id}" class="field" value={same} onchange={(e) => keep(`same:${account.id}`, e.currentTarget.value)}>
              <option value="">No, it is new</option>
              {#each accounts as a (a.id)}<option value={a.id}>It is {a.name}</option>{/each}
            </select>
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
