<script lang="ts">
  // The "Install unknown apps" screen for this app, as each skin draws it.
  import appIcon from "../../../../assets/icon.svg";
  import { getVersion } from "@tauri-apps/api/app";
  import type { Skin } from "../../skin";
  import Phone from "./Phone.svelte";

  let { skin }: { skin: Skin } = $props();
  // The version Android shows: the package's, not the Rust crate's.
  let version = $state("");
  getVersion().then(
    (v) => (version = v),
    () => {},
  );
  const warning =
    "Your phone and personal data are more vulnerable to attack by unknown apps. By installing apps from this source, you agree that you are responsible for any damage to your phone or loss of data that may result from their use.";
</script>

{#if skin === "legacy"}
  <Phone {skin}>
    <div class="l-bar">Security</div>
    <div class="l-row"><div>Screen lock</div><div class="sub">Pattern</div></div>
    <div class="l-cat">Device administration</div>
    <div class="l-row split m-target">
      <div>
        <div>Unknown sources</div>
        <div class="sub">Allow installation of apps from unknown sources</div>
      </div>
      <span class="sw legacy-sw"></span>
    </div>
    <div class="l-row"><div>Encryption &amp; credentials</div></div>
  </Phone>
{:else if skin === "samsung"}
  <Phone {skin}>
    <div class="s-head">Install unknown apps</div>
    <div class="s-nav">‹</div>
    <div class="s-card">
      <div class="s-app"><img src={appIcon} alt="" /> <span>hd-mobile</span></div>
    </div>
    <div class="s-card split m-target">
      <span>Allow from this source</span>
      <span class="sw samsung-sw"></span>
    </div>
    <div class="s-note">{warning}</div>
  </Phone>
{:else if skin === "xiaomi"}
  <Phone {skin}>
    <div class="x-nav">‹</div>
    <div class="x-title">Install unknown apps</div>
    <div class="x-app"><img src={appIcon} alt="" /><div><div class="strong">hd-mobile</div><div class="sub">{version}</div></div></div>
    <div class="x-row split m-target">
      <span>Allow from this source</span>
      <span class="sw xiaomi-sw"></span>
    </div>
    <div class="x-note">{warning}</div>
  </Phone>
{:else if skin === "oppo"}
  <Phone {skin}>
    <div class="o-nav">←</div>
    <div class="o-title">Install unknown apps</div>
    <div class="o-card">
      <div class="o-app"><img src={appIcon} alt="" /><div><div class="strong">hd-mobile</div><div class="sub">{version}</div></div></div>
      <div class="o-row split m-target">
        <span>Allow from this source</span>
        <span class="sw oppo-sw"></span>
      </div>
    </div>
    <div class="o-note">{warning}</div>
  </Phone>
{:else}
  <Phone {skin}>
    <div class="p-top"><span class="p-back">←</span><span>Install unknown apps</span></div>
    <div class="p-app">
      <img src={appIcon} alt="" />
      <div class="p-name">hd-mobile</div>
      <div class="sub">{version}</div>
    </div>
    <div class="p-card split m-target">
      <span>Allow from this source</span>
      <span class="sw pixel-sw"></span>
    </div>
    <div class="p-note"><div class="info">ⓘ</div>{warning}</div>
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

  /* Switches, all off. */
  .sw {
    flex: none;
    position: relative;
    display: inline-block;
  }
  .sw::after {
    content: "";
    position: absolute;
    border-radius: 50%;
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
    left: 2px;
    background: var(--m-sub);
    color: var(--m-bg);
    font-size: 0.6rem;
    display: grid;
    place-items: center;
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
    left: -2px;
    background: #fff;
    border: 1.5px solid #8e8e8e;
    box-sizing: border-box;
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
    left: 3px;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 25%);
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
    left: -2px;
    background: #f1f1f1;
    box-shadow: 0 1px 3px rgb(0 0 0 / 40%);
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

  /* Android 7: Settings → Security. */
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
  .l-row {
    padding: 0.6rem 0.9rem;
    font-size: 0.86rem;
    margin: 0 0.2rem;
  }
</style>
