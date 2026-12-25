<script lang="ts">
  // A phone outline for the drawn system screens. `scrim` dims the screen
  // behind a dialog, as Android does; `dim` fades the screen out so a
  // looping animation can restart without a jump. Elements with
  // `m-target on` are outlined: the next thing to tap.
  import type { Snippet } from "svelte";
  import type { Skin } from "../../skin";

  let {
    skin,
    scrim = false,
    dim = false,
    height,
    children,
  }: { skin: Skin; scrim?: boolean; dim?: boolean; height?: string; children: Snippet } = $props();
</script>

<!-- `height` fixes the screen's size when an animation would resize it. -->
<div class={[`phone ${skin}`, { scrim }]} style:min-height={height} aria-hidden="true">
  <div class="status"><span>12:30</span><span class="icons">▾ ▴ ▮</span></div>
  <div class={["content", { dim }]}>
    {@render children()}
  </div>
</div>

<style>
  .phone {
    /* Stock Android 14+ (Material 3) colours; the skins override some. */
    --m-bg: #edecf4;
    --m-card: #f8f6fc;
    --m-dialog: #ece6f0;
    --m-text: #1d1b20;
    --m-sub: #49454f;
    --m-primary: #0b57d0;
    --m-on-primary: #ffffff;
    --m-line: #cac4d0;
    --m-font: "Google Sans", Roboto, system-ui, sans-serif;
    width: 100%;
    max-width: 290px;
    margin: 0 auto;
    background: var(--m-bg);
    color: var(--m-text);
    font-family: var(--m-font);
    border: 7px solid #1f2329;
    border-radius: 26px;
    overflow: hidden;
    font-size: 0.78rem;
    line-height: 1.4;
    position: relative;
    /* Keeps the tap markers inside the drawing: under the app's own bars. */
    isolation: isolate;
    display: flex;
    flex-direction: column;
    min-height: 300px;
  }
  .samsung {
    --m-bg: #f2f2f2;
    --m-card: #fcfcfc;
    --m-dialog: #fcfcfc;
    --m-text: #010101;
    --m-sub: #6e6e6e;
    --m-primary: #3e91ff;
    --m-line: #dcdcdc;
    --m-font: "SamsungOne", "Samsung Sans", Roboto, system-ui, sans-serif;
  }
  .xiaomi {
    --m-bg: #ffffff;
    --m-card: #f7f7f7;
    --m-dialog: #ffffff;
    --m-text: #000000;
    --m-sub: #8c8c8c;
    --m-primary: #0d84ff;
    --m-line: #ececec;
    --m-font: "MiSans", Roboto, system-ui, sans-serif;
  }
  .oppo {
    --m-bg: #f5f5f5;
    --m-card: #ffffff;
    --m-dialog: #ffffff;
    --m-text: #000000;
    --m-sub: #8a8a8a;
    --m-primary: #2ab25f;
    --m-line: #e6e6e6;
    --m-font: "OPPOSans", Roboto, system-ui, sans-serif;
  }
  .legacy {
    --m-bg: #fafafa;
    --m-card: #ffffff;
    --m-dialog: #ffffff;
    --m-text: #212121;
    --m-sub: #757575;
    --m-primary: #009688;
    --m-line: #e0e0e0;
    --m-font: Roboto, system-ui, sans-serif;
  }
  @media (prefers-color-scheme: dark) {
    .phone {
      --m-bg: #141218;
      --m-card: #211f26;
      --m-dialog: #2b2930;
      --m-text: #e6e0e9;
      --m-sub: #cac4d0;
      --m-primary: #a8c7fa;
      --m-on-primary: #062e6f;
      --m-line: #49454f;
      border-color: #3a3f47;
    }
    .samsung,
    .xiaomi,
    .oppo {
      --m-bg: #000000;
      --m-card: #171717;
      --m-dialog: #242424;
      --m-text: #fafafa;
      --m-sub: #a0a0a0;
      --m-line: #2e2e2e;
    }
    .legacy {
      --m-bg: #212121;
      --m-card: #303030;
      --m-dialog: #424242;
      --m-text: #ffffff;
      --m-sub: #b0b0b0;
      --m-primary: #80cbc4;
      --m-line: #424242;
    }
  }
  .status {
    display: flex;
    justify-content: space-between;
    padding: 0.35rem 0.9rem 0.2rem;
    font-size: 0.68rem;
    font-weight: 600;
  }
  .icons {
    letter-spacing: 0.1em;
    opacity: 0.8;
  }
  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    position: relative;
    transition: opacity 0.35s ease;
  }
  .content.dim {
    opacity: 0;
  }
  .scrim .content {
    justify-content: center;
    padding: 1rem 0.7rem;
  }
  .scrim::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: 0;
    background: rgb(0 0 0 / 45%);
  }
  .phone :global(.m-target) {
    position: relative;
    border-radius: 14px;
    outline: 2.5px solid transparent;
    outline-offset: 2px;
    transition:
      outline-color 0.3s ease,
      outline-offset 0.3s ease;
  }
  .phone :global(.m-target.on) {
    outline-color: var(--accent);
    outline-offset: 4px;
  }
  @media (prefers-reduced-motion: reduce) {
    .phone :global(*),
    .phone :global(*::after),
    .content {
      transition: none !important;
    }
  }
</style>
