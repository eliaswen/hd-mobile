<script lang="ts">
  // The "Install unknown apps" screen for this app, as each skin draws it.
  // Animated: tap the switch, it turns on, then go back. Android 6 and 7 ask
  // to confirm a warning first.
  import appIcon from "../../../../assets/icon.svg";
  import { getVersion } from "@tauri-apps/api/app";
  import { fade } from "svelte/transition";
  import { t } from "../../i18n/index.svelte";
  import type { Skin } from "../../skin";
  import Phone from "./Phone.svelte";
  import Tap from "./Tap.svelte";
  import { ms, timeline } from "./timeline.svelte";

  let { skin }: { skin: Skin } = $props();
  // The version Android shows: the package's, not the Rust crate's.
  let version = $state("");
  getVersion().then(
    (v) => (version = v),
    () => {},
  );

  type Scene = "idle" | "tap" | "warn" | "ok" | "on" | "back" | "fade";
  const scene = timeline<Scene>(() =>
    skin === "legacy"
      ? [
          ["idle", 1000],
          ["tap", 950],
          ["warn", 650],
          ["ok", 950],
          ["on", 1500],
          ["fade", 450],
        ]
      : [
          ["idle", 1000],
          ["tap", 950],
          ["on", 1000],
          ["back", 950],
          ["fade", 450],
        ],
  );
  const target = $derived(scene.at === "idle" || scene.at === "tap");
  const on = $derived(scene.reached("on"));
  const tapping = $derived(scene.at === "tap");
</script>

{#snippet back(glyph: string)}
  <span class={["back m-target", { on: scene.at === "back" }]}>{glyph}{#if scene.at === "back"}<Tap />{/if}</span>
{/snippet}

{#if skin === "legacy"}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="l-bar">{t("mock.security")}</div>
    <div class="l-row"><div>{t("mock.screenLock")}</div><div class="sub">{t("mock.pattern")}</div></div>
    <div class="l-cat">{t("mock.deviceAdmin")}</div>
    <div class={["l-row split m-target", { on: target }]}>
      <div>
        <div>{t("mock.unknownSources")}</div>
        <div class="sub">{t("mock.unknownSourcesHint")}</div>
      </div>
      <span class={["sw legacy-sw", { on }]}>{#if tapping}<Tap />{/if}</span>
    </div>
    <div class="l-row"><div>{t("mock.encryption")}</div></div>
    {#if scene.at === "warn" || scene.at === "ok"}
      <div class="l-scrim" transition:fade={{ duration: ms(200) }}>
        <div class="l-dialog">
          <div class="l-title">{t("mock.unknownSources")}</div>
          <div class="l-text">
            {t("mock.unknownSourcesWarning")}
          </div>
          <div class="l-actions">
            <span>{t("mock.cancel")}</span><span class={["m-target", { on: true }]}>{t("mock.ok")}{#if scene.at === "ok"}<Tap />{/if}</span>
          </div>
        </div>
      </div>
    {/if}
  </Phone>
{:else if skin === "samsung"}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="s-head">{t("mock.unknownApps")}</div>
    <div class="s-nav">{@render back("‹")}</div>
    <div class="s-card">
      <div class="s-app"><img src={appIcon} alt="" /> <span>hd-mobile</span></div>
    </div>
    <div class={["s-card split m-target", { on: target }]}>
      <span>{t("mock.allowSource")}</span>
      <span class={["sw samsung-sw", { on }]}>{#if tapping}<Tap />{/if}</span>
    </div>
    <div class="s-note">{t("mock.unknownAppsWarning")}</div>
  </Phone>
{:else if skin === "xiaomi"}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="x-nav">{@render back("‹")}</div>
    <div class="x-title">{t("mock.unknownApps")}</div>
    <div class="x-app">
      <img src={appIcon} alt="" />
      <div><div class="strong">hd-mobile</div><div class="sub">{version}</div></div>
    </div>
    <div class={["x-row split m-target", { on: target }]}>
      <span>{t("mock.allowSource")}</span>
      <span class={["sw xiaomi-sw", { on }]}>{#if tapping}<Tap />{/if}</span>
    </div>
    <div class="x-note">{t("mock.unknownAppsWarning")}</div>
  </Phone>
{:else if skin === "oppo"}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="o-nav">{@render back("←")}</div>
    <div class="o-title">{t("mock.unknownApps")}</div>
    <div class="o-card">
      <div class="o-app">
        <img src={appIcon} alt="" />
        <div><div class="strong">hd-mobile</div><div class="sub">{version}</div></div>
      </div>
      <div class={["o-row split m-target", { on: target }]}>
        <span>{t("mock.allowSource")}</span>
        <span class={["sw oppo-sw", { on }]}>{#if tapping}<Tap />{/if}</span>
      </div>
    </div>
    <div class="o-note">{t("mock.unknownAppsWarning")}</div>
  </Phone>
{:else}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="p-top">
      <span class={["p-back m-target", { on: scene.at === "back" }]}>←{#if scene.at === "back"}<Tap />{/if}</span>
      <span>{t("mock.unknownApps")}</span>
    </div>
    <div class="p-app">
      <img src={appIcon} alt="" />
      <div class="p-name">hd-mobile</div>
      <div class="sub">{version}</div>
    </div>
    <div class={["p-card split m-target", { on: target }]}>
      <span>{t("mock.allowSource")}</span>
      <span class={["sw pixel-sw", { on }]}>{#if tapping}<Tap />{/if}</span>
    </div>
    <div class="p-note"><div class="info">ⓘ</div>{t("mock.unknownAppsWarning")}</div>
  </Phone>
{/if}

<style>
  img {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    flex: none;
  }
  .strong {
    font-weight: 600;
    font-size: 0.86rem;
  }
  .sub {
    color: var(--m-sub);
    font-size: 0.7rem;
  }
  .split {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
  }

  /* Switches: off, then `.on` once tapped. */
  .sw {
    flex: none;
    position: relative;
    display: inline-block;
    transition:
      background-color 0.25s ease,
      border-color 0.25s ease;
  }
  .sw::after {
    content: "";
    position: absolute;
    border-radius: 50%;
    transition:
      inset-inline-start 0.25s ease,
      top 0.25s ease,
      width 0.25s ease,
      height 0.25s ease,
      background-color 0.25s ease,
      border-color 0.25s ease;
  }
  .back {
    display: inline-grid;
    place-items: center;
    min-width: 30px;
    min-height: 30px;
  }
  /* ‹ is mirrored by the text direction, ← is not. */
  :global([dir="rtl"]) .p-back,
  :global([dir="rtl"]) .o-nav .back {
    transform: scaleX(-1);
  }
  .pixel-sw {
    width: 42px;
    height: 26px;
    border-radius: 999px;
    border: 2px solid var(--m-sub);
    background: color-mix(in srgb, var(--m-line) 50%, transparent);
  }
  .pixel-sw::after {
    content: "✕";
    width: 18px;
    height: 18px;
    top: 2px;
    inset-inline-start: 2px;
    background: var(--m-sub);
    color: var(--m-bg);
    font-size: 0.6rem;
    display: grid;
    place-items: center;
  }
  .pixel-sw.on {
    background: var(--m-primary);
    border-color: var(--m-primary);
  }
  .pixel-sw.on::after {
    content: "✓";
    width: 20px;
    height: 20px;
    top: 1px;
    inset-inline-start: 17px;
    background: var(--m-on-primary);
    color: var(--m-primary);
  }
  .samsung-sw {
    width: 38px;
    height: 20px;
    border-radius: 999px;
    background: #b6b6b6;
  }
  .samsung-sw::after {
    width: 22px;
    height: 22px;
    top: -1px;
    inset-inline-start: -2px;
    background: #fff;
    border: 1.5px solid #8e8e8e;
    box-sizing: border-box;
  }
  .samsung-sw.on {
    background: var(--m-primary);
  }
  .samsung-sw.on::after {
    inset-inline-start: 18px;
    border-color: var(--m-primary);
  }
  .xiaomi-sw,
  .oppo-sw {
    width: 40px;
    height: 22px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--m-sub) 35%, transparent);
  }
  .xiaomi-sw::after,
  .oppo-sw::after {
    width: 16px;
    height: 16px;
    top: 3px;
    inset-inline-start: 3px;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 25%);
  }
  .xiaomi-sw.on,
  .oppo-sw.on {
    background: var(--m-primary);
  }
  .xiaomi-sw.on::after,
  .oppo-sw.on::after {
    inset-inline-start: 21px;
  }
  .legacy-sw {
    width: 30px;
    height: 12px;
    border-radius: 999px;
    background: #bdbdbd;
  }
  .legacy-sw::after {
    width: 18px;
    height: 18px;
    top: -3px;
    inset-inline-start: -2px;
    background: #f1f1f1;
    box-shadow: 0 1px 3px rgb(0 0 0 / 40%);
  }

  .legacy-sw.on {
    background: color-mix(in srgb, var(--m-primary) 45%, transparent);
  }
  .legacy-sw.on::after {
    inset-inline-start: 14px;
    background: var(--m-primary);
  }

  /* Stock Android 16 (Material 3 Expressive). */
  .p-top {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 0.7rem;
    font-size: 1.05rem;
    font-weight: 500;
  }
  .p-back {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--m-line) 45%, transparent);
  }
  .p-app {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 0.6rem 0 0.9rem;
  }
  .p-app img {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    margin-bottom: 0.4rem;
  }
  .p-name {
    font-size: 1.05rem;
    font-weight: 600;
  }
  .p-card {
    background: var(--m-card);
    border-radius: 20px;
    margin: 0 0.5rem;
    padding: 0.75rem 0.8rem;
    font-size: 0.86rem;
    font-weight: 500;
  }
  .o-nav {
    padding: 0.5rem 0.9rem 0;
    font-size: 1.1rem;
  }
  .x-app,
  .o-app {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.4rem 0.9rem 0.8rem;
  }
  .p-note {
    padding: 0.8rem 0.9rem 1rem;
    color: var(--m-sub);
    font-size: 0.68rem;
  }
  .info {
    font-size: 1.1rem;
    line-height: 1;
    margin-bottom: 0.4rem;
  }

  /* Samsung One UI: big header, rounded cards. */
  .s-head {
    font-size: 1.55rem;
    text-align: center;
    padding: 2.6rem 1rem 1.6rem;
    line-height: 1.2;
  }
  .s-nav {
    padding: 0 0.9rem 0.4rem;
    font-size: 1.3rem;
    line-height: 1;
  }
  .s-card {
    background: var(--m-card);
    border-radius: 20px;
    margin: 0 0.5rem 0.5rem;
    padding: 0.85rem 1rem;
    font-size: 0.9rem;
  }
  .s-app {
    display: flex;
    align-items: center;
    gap: 0.7rem;
  }
  .s-note {
    padding: 0.2rem 1.4rem 1rem;
    color: var(--m-sub);
    font-size: 0.68rem;
  }

  /* Xiaomi HyperOS / MIUI: bold large title, flat list. */
  .x-nav {
    padding: 0.4rem 0.9rem 0;
    font-size: 1.4rem;
    line-height: 1;
  }
  .x-title {
    font-size: 1.6rem;
    font-weight: 700;
    padding: 0.6rem 0.9rem 0.8rem;
    line-height: 1.2;
  }
  .x-row {
    margin: 0.2rem 0.5rem;
    padding: 0.75rem 0.5rem;
    font-size: 0.9rem;
    font-weight: 500;
  }
  .x-note {
    padding: 0.4rem 1rem 1rem;
    color: var(--m-sub);
    font-size: 0.68rem;
  }

  /* ColorOS / OxygenOS / realme UI: grey page, one card. */
  .o-title {
    font-size: 1.55rem;
    font-weight: 600;
    padding: 0.8rem 0.9rem 0.8rem;
    line-height: 1.2;
  }
  .o-card {
    background: var(--m-card);
    border-radius: 16px;
    margin: 0 0.5rem;
    padding-top: 0.6rem;
  }
  .o-row {
    border-top: 1px solid var(--m-line);
    padding: 0.75rem 0.9rem;
    font-size: 0.88rem;
  }
  .o-note {
    padding: 0.6rem 1.1rem 1rem;
    color: var(--m-sub);
    font-size: 0.68rem;
  }

  /* Android 6 and 7: Settings → Security. */
  .l-bar {
    background: #263238;
    color: #fff;
    font-size: 1rem;
    font-weight: 500;
    padding: 0.9rem 0.9rem;
  }
  .l-cat {
    color: var(--m-primary);
    font-size: 0.72rem;
    font-weight: 600;
    padding: 0.7rem 0.9rem 0.1rem;
  }
  .l-scrim {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    padding: 0.8rem;
    background: rgb(0 0 0 / 45%);
  }
  .l-dialog {
    background: var(--m-dialog);
    border-radius: 2px;
    box-shadow: 0 6px 20px rgb(0 0 0 / 35%);
    padding: 1rem 1rem 0.4rem;
  }
  .l-title {
    font-size: 1rem;
    font-weight: 500;
    margin-bottom: 0.5rem;
  }
  .l-text {
    color: var(--m-sub);
    font-size: 0.78rem;
  }
  .l-actions {
    text-transform: uppercase;
    display: flex;
    justify-content: flex-end;
    gap: 0.4rem;
    margin-top: 0.6rem;
    color: var(--m-primary);
    font-weight: 600;
  }
  .l-actions span {
    padding: 0.45rem 0.7rem;
  }
  .l-row {
    padding: 0.6rem 0.9rem;
    font-size: 0.86rem;
    margin: 0 0.2rem;
  }

  /* WebView before 111, such as the last one for Android 6. */
  @supports not (color: color-mix(in srgb, red, blue)) {
    .pixel-sw:not(.on),
    .xiaomi-sw:not(.on),
    .oppo-sw:not(.on),
    .legacy-sw.on,
    .p-back {
      background: var(--m-line);
    }
  }
</style>
