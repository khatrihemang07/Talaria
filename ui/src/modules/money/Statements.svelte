<!-- Every statement kept. Removing one takes out what only it had. -->
<script lang="ts">
  import type { ScreenHost } from '../../lib/modules/types';
  import { SETTING } from '../../shell/setting-names';
  import { dayShort, plural } from './format';
  import type { MoneyStatement } from './types';

  let { statements, host }: { statements: MoneyStatement[]; host: ScreenHost } = $props();
  const day = (d: string) => `${dayShort(d)} ${d.slice(0, 4)}`;

  function remove(s: MoneyStatement) {
    host.confirm(
      'Remove this statement?',
      `${s.file} is deleted, with the payments no other statement has.`,
      'Remove',
      () => void host.act('statement_remove', { id: s.id }),
    );
  }
</script>

<div class="group" data-set={SETTING.moneyStatements}>
  <h3 class="sr">Statements</h3>
  {#each statements as s (s.id)}
    <div class="set">
      <div class="l">
        <b class="tx-break">{s.file}</b>
        <small>{s.about}{s.from && s.to ? `, ${day(s.from)} to ${day(s.to)}` : ''}. {plural(s.transactions, 'transaction')}, {s.added} new. Added {day(s.on)}.</small>
      </div>
      <button type="button" class="btn danger" aria-label="Remove {s.file}" disabled={host.off} onclick={(e) => { e.currentTarget.focus(); remove(s); }}>Remove</button>
    </div>
  {:else}
    <p class="sub">None yet.</p>
  {/each}
</div>
