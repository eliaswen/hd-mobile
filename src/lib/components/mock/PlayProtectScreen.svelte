<script lang="ts">
  // Google Play Protect's block dialog. Google draws it the same on every
  // skin (Material 3), so only the phone around it changes. Animated: tap
  // "More details", the dialog grows, then tap "Install anyway".
  import { fade, slide } from "svelte/transition";
  import type { Skin } from "../../skin";
  import Phone from "./Phone.svelte";
  import Tap from "./Tap.svelte";
  import { ms, timeline } from "./timeline.svelte";

  let { skin }: { skin: Skin } = $props();

  const t = timeline(
    () =>
      [
        ["idle", 1100],
        ["details", 950],
        ["expanded", 700],
        ["install", 950],
        ["installing", 1500],
        ["fade", 450],
      ] as const,
  );
  const expanded = $derived(t.reached("expanded"));
</script>

<Phone {skin} scrim height="400px" dim={t.at === "fade"}>
  {#if !t.reached("installing")}
    <div class="dialog">
      <svg class="logo" viewBox="0 0 24 24" width="26" height="26">
        <path d="M12 1.6 3.6 5v6.1c0 5.3 3.6 10.2 8.4 11.4 4.8-1.2 8.4-6.1 8.4-11.4V5z" fill="#01875f" />
        <path d="M10 8.3v7.4l5.6-3.7z" fill="#fff" />
      </svg>
      <div class="headline">Unsafe app blocked</div>
      <div class="body">
        This app was built for an older version of Android and doesn't include the latest privacy protections
      </div>
      <div class={["details m-target", { on: t.at === "idle" || t.at === "details" }]}>
        <span>More details</span>
        <svg viewBox="0 0 24 24" width="18" height="18" class={{ up: expanded }}
          ><path d="m7 10 5 5 5-5" fill="none" stroke="currentColor" stroke-width="2" /></svg
        >
        {#if t.at === "details"}<Tap />{/if}
      </div>
      {#if expanded}
        <div class="extra" transition:slide={{ duration: ms(350) }}>
          <div class={["install m-target", { on: t.reached("expanded") }]}>
            Install anyway
            {#if t.at === "install"}<Tap />{/if}
          </div>
        </div>
      {/if}
      <div class="actions"><span class="ok">OK</span></div>
    </div>
  {:else}
    <div class="dialog installing" in:fade={{ duration: ms(250) }}>
      <div class="headline small">Installing…</div>
      <div class="bar"><span></span></div>
    </div>
  {/if}
</Phone>

<style>
  .dialog {
    --pp-surface: #f0f4f9;
    --pp-text: #1f1f1f;
    --pp-sub: #444746;
    --pp-primary: #0b57d0;
    --pp-on-primary: #ffffff;
    --pp-line: #c4c7c5;
    position: relative;
    background: var(--pp-surface);
    color: var(--pp-text);
    font-family: "Google Sans", Roboto, system-ui, sans-serif;
    border-radius: 28px;
    padding: 1.3rem 1.2rem 1rem;
  }
  @media (prefers-color-scheme: dark) {
    .dialog {
      --pp-surface: #1e1f20;
      --pp-text: #e3e3e3;
      --pp-sub: #c4c7c5;
      --pp-primary: #a8c7fa;
      --pp-on-primary: #062e6f;
      --pp-line: #444746;
    }
  }
  .logo {
    display: block;
    margin: 0 auto 0.7rem;
  }
  .headline {
    text-align: center;
    font-size: 1.2rem;
    line-height: 1.3;
    margin-bottom: 0.7rem;
  }
  .body {
    color: var(--pp-sub);
    font-size: 0.8rem;
    margin-bottom: 0.6rem;
  }
  .details {
    display: flex;
    align-items: center;
    gap: 0.2rem;
    color: var(--pp-primary);
    font-weight: 600;
    font-size: 0.82rem;
    padding: 0.35rem 0.3rem;
    width: fit-content;
  }
  .details svg {
    transition: transform 0.3s ease;
  }
  .details svg.up {
    transform: rotate(180deg);
  }
  .extra {
    border-top: 1px solid var(--pp-line);
    margin-top: 0.3rem;
    padding-top: 0.5rem;
  }
  .install {
    color: var(--pp-primary);
    font-weight: 600;
    font-size: 0.82rem;
    padding: 0.35rem 0.3rem;
    width: fit-content;
  }
  .headline.small {
    font-size: 1rem;
    text-align: left;
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    overflow: hidden;
    background: color-mix(in srgb, var(--pp-primary) 25%, transparent);
  }
  .bar span {
    display: block;
    width: 40%;
    height: 100%;
    background: var(--pp-primary);
    animation: pp-bar 1.2s ease-in-out infinite;
  }
  @keyframes pp-bar {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 0.8rem;
  }
  .ok {
    background: var(--pp-primary);
    color: var(--pp-on-primary);
    font-weight: 600;
    font-size: 0.82rem;
    border-radius: 999px;
    padding: 0.55rem 1.4rem;
  }
</style>
