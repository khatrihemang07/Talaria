<!--
  What was typed and never reached the Mac, kept until it is saved or thrown away. Where the Mac
  has something newer it is said, so that saving never replaces it unseen.
-->
<script lang="ts">
  let {
    said = 'Not saved',
    newer = null,
    what,
    off,
    save,
    discard,
  }: {
    said?: string;
    /** What the Mac holds now, where it changed after the typing began. */
    newer?: string | null;
    what: 'note' | 'name';
    off: boolean;
    save: () => void;
    discard: () => void;
  } = $props();
</script>

<div class="tx-unsaved" role="status">
  <span class="grow">
    <b>{said}</b>
    {#if newer !== null}<small>{newer ? `It now says “${newer}”.` : 'It has since been removed.'} Saving replaces that.</small>{/if}
  </span>
  <button type="button" class="btn primary" aria-label="Save {what}" disabled={off} onclick={save}>Save</button>
  <button type="button" class="btn" onclick={discard}>Discard</button>
</div>
