<script lang="ts">
  // The system's "Do you want to install this app?" prompt, per skin.
  // Animated: tap Install, then the prompt turns into "Installing…".
  import { t } from "../../i18n/index.svelte";
  import type { Skin } from "../../skin";
  import Phone from "./Phone.svelte";
  import Tap from "./Tap.svelte";
  import { timeline } from "./timeline.svelte";

  let { skin }: { skin: Skin } = $props();

  const scene = timeline(
    () =>
      [
        ["idle", 1100],
        ["tap", 950],
        ["installing", 1600],
        ["fade", 450],
      ] as const,
  );
  const on = $derived(scene.at === "idle" || scene.at === "tap");
  const installing = $derived(scene.reached("installing"));
</script>

{#snippet progress()}
  <div class="progress"><span></span></div>
{/snippet}

{#if skin === "xiaomi"}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="x-page">
      <div class="game big"></div>
      <div class="x-name">Hay Day</div>
      <div class="sub">{installing ? t("mock.installing") : t("mock.version", { version: "1.43.150" })}</div>
      <div class="grow"></div>
      {#if installing}
        {@render progress()}
      {:else}
        <div class={["x-button m-target", { on }]}>{t("mock.install")}{#if scene.at === "tap"}<Tap />{/if}</div>
      {/if}
    </div>
  </Phone>
{:else if skin === "legacy"}
  <Phone {skin} dim={scene.at === "fade"}>
    <div class="l-head"><div class="game"></div><span>Hay Day</span></div>
    <div class="l-body">
      {#if installing}
        {t("mock.installing")}
        {@render progress()}
      {:else}
        {t("mock.legacyInstallQuestion")}
      {/if}
    </div>
    <div class="grow"></div>
    {#if !installing}
      <div class="l-actions">
        <span>{t("mock.cancel")}</span><span class={["m-target", { on }]}>{t("mock.install")}{#if scene.at === "tap"}<Tap />{/if}</span>
      </div>
    {/if}
  </Phone>
{:else if skin === "samsung"}
  <Phone {skin} scrim dim={scene.at === "fade"}>
    <div class="s-dialog">
      <div class="game"></div>
      <div class="s-name">Hay Day</div>
      {#if installing}
        <div class="s-body">{t("mock.installing")}</div>
        {@render progress()}
      {:else}
        <div class="s-body">{t("mock.installQuestion")}</div>
        <div class="s-actions">
          <span>{t("mock.cancel")}</span><span class="bar"></span><span class={["m-target", { on }]}
            >{t("mock.install")}{#if scene.at === "tap"}<Tap />{/if}</span
          >
        </div>
      {/if}
    </div>
  </Phone>
{:else}
  <Phone {skin} scrim dim={scene.at === "fade"}>
    <div class="p-dialog">
      <div class="p-head"><div class="game"></div><span>Hay Day</span></div>
      {#if installing}
        <div class="p-body">{t("mock.installing")}</div>
        {@render progress()}
      {:else}
        <div class="p-body">{t("mock.installQuestion")}</div>
        <div class="p-actions">
          <span>{t("mock.cancel")}</span><span class={["m-target", { on }]}>{t("mock.install")}{#if scene.at === "tap"}<Tap />{/if}</span>
        </div>
      {/if}
    </div>
  </Phone>
{/if}

<style>
  /* A stand-in game icon: no Supercell art is shipped. */
  .game {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: linear-gradient(135deg, #ffd25a, #f08a24);
    flex: none;
  }
  .game.big {
    width: 72px;
    height: 72px;
    border-radius: 18px;
  }
  .sub {
    color: var(--m-sub);
    font-size: 0.72rem;
  }
  .grow {
    flex: 1;
  }

  .progress {
    width: 100%;
    height: 4px;
    border-radius: 2px;
    overflow: hidden;
    margin: 0.3rem 0 0.8rem;
    background: color-mix(in srgb, var(--m-primary) 25%, transparent);
  }
  .progress span {
    display: block;
    width: 40%;
    height: 100%;
    background: var(--m-primary);
    animation: m-bar 1.2s ease-in-out infinite;
  }
  @keyframes m-bar {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }
  .p-dialog,
  .s-dialog {
    position: relative;
    background: var(--m-dialog);
    color: var(--m-text);
  }
  .p-dialog {
    border-radius: 24px;
    padding: 1.1rem 1.1rem 0.8rem;
  }
  .p-head {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    font-size: 1.15rem;
  }
  .p-body {
    color: var(--m-sub);
    margin: 0.8rem 0 1rem;
    font-size: 0.82rem;
  }
  .p-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.4rem;
    color: var(--m-primary);
    font-weight: 600;
  }
  .p-actions span {
    padding: 0.4rem 0.7rem;
  }

  .s-dialog {
    border-radius: 26px;
    padding: 1.2rem 1rem 0.5rem;
    margin-top: auto;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .s-name {
    font-weight: 700;
    font-size: 1rem;
    margin-top: 0.5rem;
  }
  .s-body {
    margin: 0.5rem 0 0.9rem;
    font-size: 0.82rem;
  }
  .s-actions {
    display: flex;
    align-items: center;
    width: 100%;
    font-weight: 700;
    color: var(--m-primary);
  }
  .s-actions span:not(.bar) {
    flex: 1;
    padding: 0.55rem 0;
  }
  .bar {
    width: 1px;
    height: 1rem;
    background: var(--m-line);
  }

  .x-page {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 2.2rem 1rem 1rem;
    gap: 0.4rem;
  }
  .x-name {
    font-weight: 700;
    font-size: 1.1rem;
    margin-top: 0.4rem;
  }
  .x-button {
    width: 100%;
    text-align: center;
    background: var(--m-primary);
    color: #fff;
    font-weight: 600;
    border-radius: 999px;
    padding: 0.7rem;
  }

  .l-head {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 1rem 0.9rem;
    font-size: 1.1rem;
    border-bottom: 1px solid var(--m-line);
  }
  .l-body {
    padding: 0.9rem;
    font-size: 0.82rem;
  }
  .l-actions {
    text-transform: uppercase;
    display: flex;
    justify-content: flex-end;
    gap: 0.4rem;
    padding: 0.5rem;
    border-top: 1px solid var(--m-line);
    color: var(--m-primary);
    font-weight: 600;
  }
  .l-actions span {
    padding: 0.45rem 0.7rem;
  }

  /* WebView before 111, such as the last one for Android 6. */
  @supports not (color: color-mix(in srgb, red, blue)) {
    .progress {
      background: var(--m-line);
    }
  }
</style>
