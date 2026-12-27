<script lang="ts">
  // The APKMirror download page (always in English), drawn loosely (no site art), and the way to
  // the file: scroll past the ads to DOWNLOAD APK, close the ad that may pop
  // up, then accept the download prompt of the user's browser.
  import { fade, fly } from "svelte/transition";
  import type { BrowserFlow } from "../../browser";
  import { t } from "../../i18n/index.svelte";
  import type { Skin } from "../../skin";
  import Phone from "./Phone.svelte";
  import Tap from "./Tap.svelte";
  import { ms, timeline } from "./timeline.svelte";

  let { skin, abi, browser }: { skin: Skin; abi: string; browser: BrowserFlow } = $props();

  type Scene = "top" | "scroll" | "download" | "ad" | "close" | "save" | "confirm" | "done" | "fade";
  const scene = timeline<Scene>(() => [
    ["top", 1100],
    ["scroll", 1400],
    ["download", 950],
    // Brave's ad blocker removes the pop-up ad.
    ...(browser === "brave"
      ? []
      : ([
          ["ad", 700],
          ["close", 950],
        ] as const)),
    ["save", 600],
    ["confirm", 950],
    ["done", 2200],
    ["fade", 450],
  ]);

  // How far the page scrolls to bring the button to the middle of the screen.
  let viewport = $state<HTMLElement | null>(null);
  let button = $state<HTMLElement | null>(null);
  let width = $state(0);
  const offset = $derived.by(() => {
    void width;
    if (!viewport || !button) return 0;
    return Math.max(0, button.offsetTop + button.offsetHeight / 2 - viewport.clientHeight * 0.5);
  });
  const scrolled = $derived(scene.reached("scroll"));
  const ad = $derived(scene.at === "ad" || scene.at === "close");
  const prompt = $derived(scene.at === "save" || scene.at === "confirm");
  const themed = $derived(browser !== "samsung" && browser !== "firefox");
  const fileName = $derived(`com.supercell.hayday_1_43_150-1598_minAPI16(${abi})(nodpi)_apkmirror.com.apk`);
</script>

{#snippet ph(w: string)}
  <span class="ph" style:width={w}></span>
{/snippet}

{#snippet download(label: string, cls: string)}
  <span class="{cls} m-target on">{label}{#if scene.at === "confirm"}<Tap />{/if}</span>
{/snippet}

<Phone {skin} dim={scene.at === "fade"}>
  <div class={["toolbar", { themed }]} dir="ltr">
    <span class="home">⌂</span>
    <span class="url">apkmirror.com/apk/supercell/hay-day…</span>
    <span class="tabs">1</span>
  </div>
  <div class="viewport" bind:this={viewport} bind:clientWidth={width}>
    <div class={["page", { scrolled }]} dir="ltr" style:transform="translateY({scrolled ? -offset : 0}px)">
      <div class="site"><span class="menu">☰</span> APKMirror</div>
      <div class="title">
        <div class="game"></div>
        <div>
          <div class="name">Hay Day 1_43_150 ({abi}) (nodpi)</div>
          <div class="by">By Supercell</div>
        </div>
      </div>
      <div class="ad-slot">Advertisement</div>
      <div class="tabs-row"><span class="active">DOWNLOAD</span><span>WHAT'S NEW</span><span>DESCRIPTION</span></div>
      <div class="details">
        <div class="row"><span class="icon"></span>Version: 1_43_150 (1598)</div>
        <div class="row"><span class="icon"></span>{@render ph("60%")}</div>
        <div class="row"><span class="icon"></span>Min: Android 4.1</div>
        <div class="row"><span class="icon"></span>{@render ph("45%")}</div>
      </div>
      <div class="ad-slot tall">Advertisement</div>
      <div class="verified"><span class="check">✓</span> Verified safe to install</div>
      <div class={["dl m-target", { on: scene.at === "scroll" || scene.at === "download" }]} bind:this={button}>
        <span class="arrow">⤓</span>
        <span><strong>DOWNLOAD APK</strong><small>110.50 MB</small></span>
        {#if scene.at === "download"}<Tap />{/if}
      </div>
      <div class="newer">A more recent upload may be available below!</div>
      <div class="ad-slot tall">Advertisement</div>
    </div>

    {#if scene.at === "scroll"}
      <span class="swipe" aria-hidden="true"></span>
    {/if}

    {#if ad}
      <div class="overlay blur" in:fade={{ duration: ms(220) }} out:fade={{ duration: ms(100) }}>
        <span class="close m-target on">{t("mock.close")}{#if scene.at === "close"}<Tap />{/if}</span>
        <div class="ad-card">
          <span class="ad-label">{t("mock.ad")}</span>
          {@render ph("80%")}
          {@render ph("55%")}
          <span class="ad-button"></span>
        </div>
      </div>
    {/if}

    {#if prompt}
      {#if browser === "firefox"}
        <!-- Firefox: a sheet from the bottom. -->
        <div class="overlay bottom" transition:fade={{ duration: ms(220) }}>
          <div class="sheet" in:fly={{ y: 80, duration: ms(260) }}>
            <div class="sheet-title">{t("mock.downloadFile")}</div>
            <div class="sheet-file">{fileName}</div>
            <div class="sheet-size">110.50 MB</div>
            <div class="sheet-actions">
              <span>{t("mock.cancel")}</span>
              {@render download(t("mock.download"), "ff-primary")}
            </div>
          </div>
        </div>
      {:else if browser === "samsung"}
        <!-- Samsung Internet warns about APK files. -->
        <div class="overlay bottom" transition:fade={{ duration: ms(220) }}>
          <div class="sb-dialog">
            <div class="sb-title">{t("mock.downloadFileQuestion")}</div>
            <div class="sb-text">{t("mock.downloadHarm", { file: fileName })}</div>
            <div class="sb-actions">
              <span>{t("mock.cancel")}</span><span class="sb-bar"></span>{@render download(t("mock.download"), "sb-primary")}
            </div>
          </div>
        </div>
      {:else if browser === "other"}
        <div class="overlay" transition:fade={{ duration: ms(220) }}>
          <div class="generic">
            <div class="cd-title">{t("mock.downloadThisQuestion")}</div>
            <div class="cd-field">{fileName}</div>
            <div class="cd-actions">
              <span>{t("mock.cancel")}</span>
              {@render download(t("mock.download"), "cd-primary")}
            </div>
          </div>
        </div>
      {:else}
        <!-- Chromium: "Choose where to download". -->
        <div class="overlay" transition:fade={{ duration: ms(220) }}>
          <div class="chrome-dialog">
            <div class="cd-title">{t("mock.chooseWhere")}</div>
            <div class="cd-size">110.50 MB</div>
            <div class="cd-field">{fileName}</div>
            <div class="cd-field">{t("mock.downloads")}</div>
            <div class="cd-actions">
              <span>{t("mock.cancel")}</span>
              {@render download(t("mock.download"), "cd-primary")}
            </div>
          </div>
        </div>
      {/if}
    {/if}

    {#if scene.at === "done"}
      {#if browser === "chrome" || browser === "brave"}
        <div class="toast" in:fly={{ y: -24, duration: ms(300) }} out:fade={{ duration: ms(200) }}>
          <span class="tick">✓</span>
          <span class="grow"><strong>{t("mock.fileDownloaded")}</strong><small>(110.50 MB)</small></span>
          <span class="open">{t("mock.open")}</span>
        </div>
      {:else}
        <div class="toast low" in:fly={{ y: 24, duration: ms(300) }} out:fade={{ duration: ms(200) }}>
          <span class="tick">✓</span>
          <span class="grow"><strong>{browser === "firefox" ? t("mock.downloadCompleted") : t("mock.downloaded")}</strong><small
              >{fileName}</small
            ></span>
          <span class="open">{t("mock.open")}</span>
        </div>
      {/if}
    {/if}
  </div>
  {#if browser === "samsung"}
    <div class="bottombar"><span>‹</span><span>›</span><span>⌂</span><span>❐</span><span>☰</span></div>
  {/if}
</Phone>

<style>
  /* A web page: light whatever the phone's theme. Chromium browsers tint
     their toolbar with the site's colour; the others keep their own. */
  .toolbar {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.3rem 0.5rem 0.45rem;
    background: #f3f3f3;
    color: #333;
  }
  .toolbar.themed {
    background: #1a8fe3;
    color: #fff;
  }
  .home {
    font-size: 1rem;
    line-height: 1;
  }
  .url {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    background: rgb(127 127 127 / 18%);
    border-radius: 999px;
    padding: 0.2rem 0.6rem;
    font-size: 0.68rem;
  }
  .tabs {
    border: 1.5px solid currentColor;
    border-radius: 4px;
    font-size: 0.6rem;
    padding: 0 0.25rem;
  }
  .viewport {
    position: relative;
    height: 330px;
    overflow: hidden;
    background: #fff;
    color: #222;
  }
  /* Only the scroll down animates: back to the top is a jump while faded. */
  .page.scrolled {
    transition: transform 1.1s cubic-bezier(0.45, 0, 0.2, 1);
  }
  .site {
    background: #1a8fe3;
    color: #fff;
    font-size: 0.95rem;
    padding: 0.5rem 0.6rem;
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }
  .menu {
    opacity: 0.9;
  }
  .title {
    display: flex;
    gap: 0.6rem;
    padding: 0.7rem 0.6rem;
  }
  /* A stand-in game icon: no Supercell art is shipped. */
  .game {
    flex: none;
    width: 44px;
    height: 44px;
    border-radius: 4px;
    background: linear-gradient(135deg, #ffd25a, #f08a24);
  }
  .name {
    font-size: 0.9rem;
    line-height: 1.25;
  }
  .by {
    color: #666;
    font-size: 0.72rem;
  }
  .ad-slot {
    background: #eee;
    color: #9aa7b4;
    font-size: 0.62rem;
    text-align: center;
    padding-top: 0.25rem;
    height: 70px;
  }
  .ad-slot.tall {
    height: 110px;
  }
  .tabs-row {
    display: flex;
    gap: 0.8rem;
    padding: 0.5rem 0.6rem 0;
    font-size: 0.6rem;
    font-weight: 600;
    color: #1a8fe3;
    border-bottom: 1px solid #e5e5e5;
    white-space: nowrap;
    overflow: hidden;
  }
  .tabs-row span {
    padding-bottom: 0.35rem;
  }
  .tabs-row .active {
    border-bottom: 2px solid #1a8fe3;
  }
  .details {
    padding: 0.3rem 0.6rem;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.7rem;
    padding: 0.35rem 0;
    border-bottom: 1px solid #eee;
  }
  .icon {
    flex: none;
    width: 14px;
    height: 14px;
    border-radius: 3px;
    background: #1a8fe3;
  }
  .ph {
    display: block;
    height: 0.55rem;
    border-radius: 3px;
    background: #e3e3e3;
  }
  .verified {
    text-align: center;
    color: #1a8fe3;
    font-size: 0.72rem;
    padding: 0.7rem 0 0.4rem;
  }
  .check {
    display: inline-grid;
    place-items: center;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #1a8fe3;
    color: #fff;
    font-size: 0.55rem;
  }
  .dl {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.6rem;
    width: 72%;
    margin: 0 auto;
    padding: 0.45rem;
    border-radius: 2px;
    background: #1a8fe3;
    color: #fff;
  }
  .dl.m-target {
    border-radius: 2px;
  }
  .arrow {
    font-size: 1.2rem;
    line-height: 1;
  }
  .dl strong,
  .toast strong {
    display: block;
    font-size: 0.8rem;
  }
  .dl small,
  .toast small {
    display: block;
    font-size: 0.65rem;
    text-align: center;
  }
  .newer {
    color: #d32f2f;
    font-size: 0.68rem;
    font-weight: 600;
    text-align: center;
    padding: 0.6rem 0.5rem;
  }

  .swipe {
    position: absolute;
    left: 50%;
    top: 75%;
    width: 30px;
    height: 30px;
    margin: -15px;
    border-radius: 50%;
    z-index: 10;
    background: color-mix(in srgb, var(--accent) 45%, transparent);
    border: 2px solid #fff;
    box-shadow:
      0 0 0 2px var(--accent),
      0 3px 10px rgb(0 0 0 / 35%);
    animation: swipe 1.2s cubic-bezier(0.45, 0, 0.2, 1) both;
  }
  @keyframes swipe {
    0% {
      opacity: 0;
      transform: translateY(0) scale(1.4);
    }
    15% {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
    80% {
      opacity: 1;
      transform: translateY(-120px);
    }
    100% {
      opacity: 0;
      transform: translateY(-130px);
    }
  }

  .overlay {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    /* Not as wide as the file name, which is cut off instead. */
    grid-template-columns: minmax(0, 1fr);
    place-items: center;
    padding: 0.7rem;
    background: rgb(0 0 0 / 45%);
  }
  .overlay.blur {
    background: rgb(90 90 90 / 70%);
    backdrop-filter: blur(3px);
  }
  .close {
    position: absolute;
    top: 0.5rem;
    right: 0.5rem;
    background: #eee;
    color: #222;
    border-radius: 999px;
    padding: 0.2rem 0.65rem;
    font-size: 0.72rem;
  }
  .close.m-target {
    position: absolute;
    border-radius: 999px;
  }
  .ad-card {
    width: 100%;
    background: #fff;
    border-radius: 6px;
    padding: 0.9rem 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .ad-label {
    font-size: 0.6rem;
    color: #888;
  }
  .ad-button {
    height: 1.6rem;
    border-radius: 999px;
    background: #2a2a2a;
    margin-top: 0.3rem;
  }

  .chrome-dialog {
    width: 100%;
    background: #f7f2fa;
    color: #1d1b20;
    border-radius: 22px;
    padding: 1rem 1rem 0.7rem;
  }
  .cd-title {
    font-size: 0.95rem;
  }
  .cd-size {
    color: #49454f;
    font-size: 0.68rem;
    margin-bottom: 0.4rem;
  }
  .generic .cd-field {
    margin-inline-start: 0;
  }
  .cd-field {
    font-size: 0.72rem;
    border-bottom: 1px solid #49454f;
    padding: 0.35rem 0 0.15rem;
    margin-inline-start: 1.4rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cd-actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 0.6rem;
    margin-top: 0.8rem;
    font-size: 0.75rem;
    font-weight: 600;
    color: #4a5c92;
  }
  .cd-primary {
    background: #4a5c92;
    color: #fff;
    padding: 0.4rem 0.9rem;
  }
  .cd-primary.m-target {
    border-radius: 999px;
  }

  .toast {
    position: absolute;
    top: 0.4rem;
    left: 0.4rem;
    right: 0.4rem;
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    background: #f7f2fa;
    color: #1d1b20;
    border-radius: 14px;
    padding: 0.5rem 0.7rem;
    box-shadow: 0 4px 14px rgb(0 0 0 / 25%);
  }
  .toast small {
    text-align: start;
    color: #49454f;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .toast .grow {
    min-width: 0;
  }
  .toast.low {
    top: auto;
    bottom: 0.4rem;
  }

  .overlay.bottom {
    align-items: end;
    padding: 0.5rem;
  }
  .sheet {
    width: 100%;
    background: #fff;
    color: #15141a;
    border-radius: 14px 14px 8px 8px;
    padding: 0.9rem 0.9rem 0.7rem;
  }
  .sheet-title {
    font-weight: 600;
    font-size: 0.9rem;
  }
  .sheet-file {
    font-size: 0.7rem;
    margin-top: 0.4rem;
    word-break: break-all;
  }
  .sheet-size {
    font-size: 0.65rem;
    color: #5b5b66;
  }
  .sheet-actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 0.7rem;
    margin-top: 0.7rem;
    font-size: 0.75rem;
    font-weight: 600;
    color: #592acb;
  }
  .ff-primary {
    background: #592acb;
    color: #fff;
    padding: 0.4rem 0.9rem;
  }
  .ff-primary.m-target {
    border-radius: 6px;
  }

  .sb-dialog {
    width: 100%;
    background: #fcfcfc;
    color: #111;
    border-radius: 24px;
    padding: 1rem 1rem 0.4rem;
    margin-bottom: 0.3rem;
  }
  .sb-title {
    font-weight: 700;
    font-size: 0.9rem;
  }
  .sb-text {
    font-size: 0.7rem;
    margin: 0.4rem 0 0.6rem;
    word-break: break-word;
  }
  .sb-actions {
    display: flex;
    align-items: center;
    font-weight: 700;
    font-size: 0.78rem;
    color: #3e91ff;
  }
  .sb-actions > span:not(.sb-bar) {
    flex: 1;
    text-align: center;
    padding: 0.5rem 0;
  }
  .sb-bar {
    width: 1px;
    height: 1rem;
    background: #dcdcdc;
  }
  .bottombar {
    display: flex;
    justify-content: space-around;
    padding: 0.35rem 0;
    background: #f3f3f3;
    color: #444;
    font-size: 0.95rem;
  }

  .generic {
    width: 100%;
    background: #fff;
    color: #222;
    border-radius: 12px;
    padding: 1rem 1rem 0.7rem;
  }
  .tick {
    color: #4a5c92;
    font-weight: 700;
  }
  .grow {
    flex: 1;
  }
  .open {
    color: #4a5c92;
    font-weight: 600;
    font-size: 0.75rem;
  }

  @media (prefers-reduced-motion: reduce) {
    .swipe {
      animation: none;
      top: 40%;
    }
  }

  /* WebView before 111, such as the last one for Android 6. */
  @supports not (color: color-mix(in srgb, red, blue)) {
    .swipe {
      background: rgb(20 184 166 / 45%);
    }
  }
</style>
