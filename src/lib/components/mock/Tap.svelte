<script lang="ts">
  // A finger tap drawn over the element that holds it (which must be
  // positioned): the dot lands, presses at ~60% of its run, and a ripple
  // spreads. Mount it for one tap scene; it fades as it leaves.
  import { fade } from "svelte/transition";
  import { ms } from "./timeline.svelte";

  let { x = "50%", y = "50%" }: { x?: string; y?: string } = $props();
</script>

<span class="tap" style:left={x} style:top={y} out:fade={{ duration: ms(250) }}>
  <span class="ring"></span>
  <span class="dot"></span>
</span>

<style>
  .tap {
    position: absolute;
    width: 0;
    height: 0;
    z-index: 10;
    pointer-events: none;
  }
  .dot,
  .ring {
    position: absolute;
    left: -15px;
    top: -15px;
    width: 30px;
    height: 30px;
    border-radius: 50%;
  }
  .dot {
    background: color-mix(in srgb, var(--accent) 45%, transparent);
    border: 2px solid #fff;
    box-shadow:
      0 0 0 2px var(--accent),
      0 3px 10px rgb(0 0 0 / 35%);
    animation: tap-dot 1s cubic-bezier(0.3, 0.7, 0.4, 1) both;
  }
  .ring {
    border: 3px solid var(--accent);
    animation: tap-ring 1s ease-out both;
  }
  @keyframes tap-dot {
    0% {
      opacity: 0;
      transform: scale(1.7);
    }
    30%,
    50% {
      opacity: 1;
      transform: scale(1);
    }
    62% {
      transform: scale(0.72);
    }
    80%,
    100% {
      opacity: 1;
      transform: scale(0.95);
    }
  }
  @keyframes tap-ring {
    0%,
    56% {
      opacity: 0;
      transform: scale(0.7);
    }
    62% {
      opacity: 0.9;
    }
    100% {
      opacity: 0;
      transform: scale(2.6);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .dot,
    .ring {
      animation: none;
    }
    .ring {
      opacity: 0;
    }
  }

  /* WebView before 111, such as the last one for Android 6. */
  @supports not (color: color-mix(in srgb, red, blue)) {
    .dot {
      background: rgb(20 184 166 / 45%);
    }
  }
</style>
