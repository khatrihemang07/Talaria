<!-- A mail's files. Nothing is opened: each can be saved. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import type { BodyHost } from '../../lib/modules/types';
  import { acts, type Message } from './adapter';
  import { saveFile, savingOf } from './saving.svelte';
  import type { MailFile } from './types';
  import { fileSize } from './words';

  let { message, conversation, host }: { message: Message; conversation: string; host: BodyHost } =
    $props();

  /** The engine's own Mac saves it itself; anything else is sent the file. */
  function save(file: MailFile) {
    if (host.onEngine)
      host.run({
        label: 'Save',
        stays: true,
        act: () => acts.fileSave(message.id, file.id),
      });
    else void saveFile(host, conversation, message.id, file);
  }

  const shown = $derived(
    message.files.map((file) => {
      const own = savingOf(message.id, file.id);
      const state = file.state;
      const busy = own?.state === 'busy' || state.state === 'fetching';
      let said = '';
      if (busy) said = 'Fetching';
      else if (own?.state === 'done') said = own.where;
      else if (own?.state === 'failed') said = own.reason;
      else if (state.state === 'saved') said = `Saved to Documents/Talaria as ${state.name}.`;
      else if (state.state === 'failed') said = state.reason;
      const wrong = own?.state === 'failed' || (!own && state.state === 'failed');
      return { file, busy, said, wrong };
    }),
  );
</script>

<ul class="files" aria-label="Files">
  {#each shown as { file, busy, said, wrong } (file.id)}
    <li>
      <span class="mark"><Icon name="clip" /></span>
      <span class="name">
        <b>{file.name}</b>
        <span class="sub">{fileSize(file.size)}</span>
        <span class={wrong ? 'err' : 'sub'} aria-live="polite">{said}</span>
      </span>
      <button type="button" class="btn" aria-label="Save {file.name}" disabled={host.off || busy} onclick={() => save(file)}>
        {#if busy}<span class="spin" aria-hidden="true"></span>{/if}Save
      </button>
    </li>
  {/each}
</ul>
