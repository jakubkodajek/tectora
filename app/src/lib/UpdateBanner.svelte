<script lang="ts">
  // Offers the newer version of the app the update server has, in the job
  // library. Without internet it offers nothing (the backend logs why). The
  // install itself is updateflow.svelte.ts.
  import { onMount } from "svelte";
  import { t } from "./i18n.svelte";
  import { installStatus } from "./update";
  import { installUpdate, restartUpdate, showBanner, updateFlow } from "./updateflow.svelte";

  onMount(showBanner);
</script>

{#if updateFlow.update}
  {@const version = updateFlow.update.version}
  <div class="update" role="status">
    <i class="dot"></i>
    {#if updateFlow.phase === "installing"}
      <span class="text">{installStatus(t, version, updateFlow.progress)}</span>
    {:else if updateFlow.phase === "ready" || updateFlow.phase === "restarting"}
      <span class="text">{t("update.ready", { version })}</span>
      <button class="btn sm" onclick={restartUpdate}>{t("update.restart")}</button>
    {:else}
      <span class="text">{t("update.available", { version })}</span>
      <button class="btn sm" onclick={installUpdate}>{t("update.install")}</button>
    {/if}
  </div>
{/if}

<style>
  .update {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
    padding: 8px 12px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--surface);
    font-size: 13px;
  }
  .dot {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 1px;
    background: var(--accent);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
</style>
