<!-- A mail's own design, in a shadow root where neither it nor Talaria can touch the other. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { openLink } from '../../lib/client/open-link';
  import type { BodyHost } from '../../lib/modules/types';
  import { pressLink, seen } from './links';
  import PlainText from './PlainText.svelte';
  import { whenLifted } from './fingers';
  import { BASE, DARK } from './mail-styles';
  import { safeMail } from './safe-html';
  import { allow, drawing, stoppedTalaria, whenPainted } from './safety';

  let {
    id,
    html,
    text,
    view,
    loading = false,
  }: {
    /** The mail's, noted while its design is drawn. */
    id: string;
    html: string;
    /** The mail's plain words, shown if its design cannot be drawn. */
    text: string;
    view: BodyHost;
    loading?: boolean;
  } = $props();

  let failed = $state(false);
  // Read once: the message is another component for another mail.
  let stopped = $state(untrack(() => stoppedTalaria(id)));
  let host = $state<HTMLElement>();
  let page = $state.raw<HTMLElement | null>(null);

  const style = (css: string) => {
    const element = document.createElement('style');
    element.textContent = css;
    return element;
  };

  function design() {
    allow(id);
    stopped = false;
  }

  /** A link leaves Talaria; the mail never navigates it. */
  function follow(event: Event) {
    const link = event
      .composedPath()
      .find((x): x is HTMLAnchorElement => x instanceof HTMLAnchorElement);
    if (!link) return;
    if (!link.hasAttribute('href')) return event.preventDefault();
    pressLink(event, link.href, () => seen(link), view.confirm, openLink);
  }

  /** An image that cannot be drawn leaves its words, not a broken picture. */
  function broken(event: Event) {
    const image = event.target;
    if (image instanceof HTMLImageElement) image.replaceWith(image.alt);
  }

  /** A mail wider than the room is made smaller until it fits. */
  function fit() {
    if (!host || !page) return;
    page.style.removeProperty('width');
    page.style.removeProperty('zoom');
    const room = host.clientWidth;
    const needs = page.scrollWidth;
    if (!room || needs <= room + 1) return;
    page.style.width = `${needs}px`;
    page.style.zoom = String(room / needs);
  }

  function draw(source: string, waiting: boolean) {
    if (!host) return;
    const root = host.shadowRoot ?? host.attachShadow({ mode: 'open' });
    const drawn = drawing(id);
    let mail: ReturnType<typeof safeMail>;
    try {
      mail = safeMail(source, waiting);
    } catch {
      failed = true;
      drawn();
      return;
    }
    failed = false;
    const held = root.activeElement as HTMLAnchorElement | null;
    mail.page.toggleAttribute('data-dark', view.dark);
    root.replaceChildren(style(BASE), style(mail.css), style(DARK), mail.page);
    page = mail.page;
    fit();
    whenPainted(drawn);
    // The link that had focus still has it.
    if (held)
      [...mail.page.querySelectorAll('a')].find((a) => a.href === held.href)?.focus();
  }

  $effect(() => {
    const source = html;
    const waiting = loading;
    if (!host || stopped) return;
    // Drawn again only once no finger is down: taking away what it is on would end its touch.
    return untrack(() => {
      if (page) return whenLifted(() => draw(source, waiting));
      draw(source, waiting);
    });
  });

  $effect(() => {
    if (!host) return;
    const root = host.shadowRoot ?? host.attachShadow({ mode: 'open' });
    let width = host.clientWidth;
    let frame = 0;
    // Making it smaller changes its size, which from inside the observer would set it off again
    // within one frame, for ever.
    const resized = new ResizeObserver(() => {
      if (!host || host.clientWidth === width) return;
      width = host.clientWidth;
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(fit);
    });
    resized.observe(host);
    root.addEventListener('click', follow);
    root.addEventListener('auxclick', follow);
    root.addEventListener('contextmenu', follow);
    root.addEventListener('load', fit, true);
    root.addEventListener('error', broken, true);
    return () => {
      cancelAnimationFrame(frame);
      resized.disconnect();
      root.removeEventListener('click', follow);
      root.removeEventListener('auxclick', follow);
      root.removeEventListener('contextmenu', follow);
      root.removeEventListener('load', fit, true);
      root.removeEventListener('error', broken, true);
    };
  });

  $effect(() => {
    page?.toggleAttribute('data-dark', view.dark);
  });
</script>

{#if stopped}
  <div class="stopped">
    <p class="sub">This mail is shown as plain text because its design made Talaria stop.</p>
    <button type="button" class="btn" onclick={design}>Show the design</button>
  </div>
{/if}
{#if failed || stopped}<PlainText {text} host={view} />{/if}
<!--
  The wall is Talaria's own element: nothing inside the shadow root can reach it, so whatever the
  mail's styles say, even of its host, nothing is painted or pressed outside this box. The host
  starts from nothing of ours.
-->
<div class="mailwall" hidden={failed || stopped}>
  <div
    class="mailframe"
    data-shadow
    bind:this={host}
    style="all: initial; display: block; position: relative; overflow: hidden; contain: layout paint style; isolation: isolate"
  ></div>
</div>
