<!-- The box: ask about it, or say what was decided. The words stay until they are taken. -->
<script lang="ts">
  import Icon from '../../lib/design/Icon.svelte';
  import { acts } from './adapter';
  import type { Screen } from './view.svelte';

  let { screen, id }: { screen: Screen; id: string } = $props();
  const host = $derived(screen.host);
  const key = $derived(`mail:box:${id}`);
  const text = $derived(host.draft(key) ?? '');
  let sending = $state(false);

  async function say(event: SubmitEvent) {
    event.preventDefault();
    const words = text.trim();
    if (!words || sending || host.off) return;
    sending = true;
    const [of, at] = [id, key];
    const change = acts.say(of, words);
    const done = await host.act(change.name, change.input);
    // Kept where it did not get there, or where more was typed meanwhile.
    if (done && host.draft(at)?.trim() === words) host.setDraft(at, undefined);
    sending = false;
  }
</script>

<form class="f-ask" onsubmit={say}>
  <span class="f-field">
    <Icon name="sparkle" />
    <input class="f-input" type="text" aria-label="Ask, or say what you decided" placeholder="Ask, or say what you decided" value={text} autocomplete="off" enterkeyhint="send" oninput={(e) => host.setDraft(key, e.currentTarget.value || undefined)} />
    <button type="submit" class="f-go" aria-label="Send what you said" disabled={host.off}><Icon name="send" /></button>
  </span>
</form>
