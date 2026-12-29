<script lang="ts">
  // The selected hand-drawn roof line or added face (DACAD: Dachlinienbox,
  // Neue Dachfläche), docked like the wall bar.
  import Icon from "./Icon.svelte";
  import { hscroll } from "./hscroll";
  import { m2, num } from "./format";
  import { isUnusual } from "./plausible";
  import { t } from "./i18n.svelte";
  import { COUNTED, MANUAL_CODES, lineLength, withQueued, type ManualSel } from "./manual";
  import { api } from "./api";
  import { latest } from "./latest";
  import { materialIds, materialName } from "./materials";
  import { notifyError } from "./notify.svelte";
  import { onDestroy } from "svelte";
  import type { ManualFace, ManualLine, Project } from "./types";
  import { numeric } from "./numeric.svelte";
  import { textfield } from "./textfield";
  import { pageStep, stepIndex } from "./itemstep";
  import { freshBar, pressTooSoon } from "./dblclick";

  let {
    project,
    sel = $bindable(),
    online,
    onface,
    ontopart,
    busy = false,
    ondelete,
  }: {
    project: Project;
    sel: ManualSel;
    /** Queues the fields typed for line `at`; resolves to the reason when they were not stored. */
    online: (patch: Partial<ManualLine>, at: number) => Promise<string | undefined>;
    /** The same for face `at`. */
    onface: (patch: Partial<ManualFace>, at: number) => Promise<string | undefined>;
    /** Replaces the selected face with a building part of the same outline. */
    ontopart?: () => void;
    /** "Make it a building" is under way: its button is off (UI-308). */
    busy?: boolean;
    ondelete: () => void;
  } = $props();
  // The bar replaces the face tool's bar right after "Close face", with
  // Delete where Close was: a double click on Close must not delete (UI-103).
  const shownAt = performance.now();

  const list = $derived(sel ? (sel.kind === "line" ? (project.manual_lines ?? []) : (project.manual_faces ?? [])) : []);
  const storedLine = $derived(sel?.kind === "line" ? (project.manual_lines ?? [])[sel.index] ?? null : null);
  const storedFace = $derived(sel?.kind === "face" ? (project.manual_faces ?? [])[sel.index] ?? null : null);
  /** The line or face the fields edit now: a field reused for the next one forgets the one before (UI-403). */
  const itemKey = $derived(sel ? `${sel.kind}:${sel.index}` : "");

  /**
   * The edits still in the editor's queue, oldest first, each with the item
   * it was made for (and how many there were: another list is another item).
   * The bar shows the item with them: the core may take a while over a
   * line's type, and the list must not show the old type again meanwhile,
   * nor a value put back count as unchanged (PROD-002, PROD-006). A refused
   * one leaves the list, so its field shows the stored value.
   */
  let queued = $state.raw<{ item: string; patch: Partial<ManualLine> | Partial<ManualFace> }[]>([]);
  const queueKey = $derived(`${itemKey}/${list.length}`);
  const mine = $derived(queued.filter((q) => q.item === queueKey).map((q) => q.patch));
  const line = $derived(storedLine && withQueued(storedLine, mine as Partial<ManualLine>[]));
  const face = $derived(storedFace && withQueued(storedFace, mine as Partial<ManualFace>[]));

  function track(patch: Partial<ManualLine> | Partial<ManualFace>, sent: Promise<string | undefined>) {
    const q = { item: queueKey, patch };
    queued = [...queued, q];
    return sent.finally(() => (queued = queued.filter((x) => x !== q)));
  }
  /** Only the fields typed are the user's: the rest is the line as the edits before left it. */
  const setLine = (patch: Partial<ManualLine>) => (sel?.kind === "line" ? track(patch, online(patch, sel.index)) : undefined);
  const setFace = (patch: Partial<ManualFace>) => (sel?.kind === "face" ? track(patch, onface(patch, sel.index)) : undefined);

  // The face's area comes from the core (`ManualFace::area`), asked again
  // after a pause while its corners or pitch change.
  let area = $state<number | null>(null);
  const askArea = latest(
    (f: ManualFace) => api.faceArea(f),
    (a) => (area = a),
    (e) => {
      area = null;
      notifyError(e, "calc");
    },
    60,
  );
  onDestroy(() => askArea.stop());
  $effect(() => {
    if (storedFace) askArea.ask($state.snapshot(storedFace) as ManualFace);
    else {
      askArea.stop();
      area = null;
    }
  });

  function step(d: number) {
    const next = sel ? stepIndex(sel.index, list.length, d) : null;
    if (sel && next !== null) sel = { kind: sel.kind, index: next };
  }
</script>

<div class="bar field-row" role="toolbar" aria-label={t(sel?.kind === "face" ? "manual.face" : "manual.line")} use:pageStep={step} use:freshBar use:hscroll>
  {#if sel}
    <div class="nav">
      <button class="icon-btn" onclick={() => step(-1)} title="{t('opening.prev')} (PageUp)" aria-label={t("opening.prev")}><Icon name="left" /></button>
      <div class="which">
        <strong>{t(sel.kind === "face" ? "manual.faceN" : "manual.lineN", { n: sel.index + 1 })}</strong>
        <span>{t("def.of", { n: list.length })}</span>
      </div>
      <button class="icon-btn" onclick={() => step(1)} title="{t('opening.next')} (PageDown)" aria-label={t("opening.next")}><Icon name="right" /></button>
    </div>
    {#if line}
      <label>
        <span>{t("manual.type")}</span>
        <select value={line.code} onchange={(e) => setLine({ code: e.currentTarget.value })}>
          {#each MANUAL_CODES as c}<option value={c}>{t(`manual.code.${c}`)}</option>{/each}
        </select>
      </label>
      <!-- A length that is unusually large (a lost decimal comma): marked as the wall bar marks a wall's (core C5, toolbar check U9). -->
      <!-- Length and its "measured" link stay together on one line (review UI-004). -->
      <div class="len">
      <label title={isUnusual("length", lineLength(line)) ? t("edge.unusualHint", { v: num(lineLength(line)) }) : undefined}>
        <span>{t("manual.length")}{#if isUnusual("length", lineLength(line))}<b class="mark" data-testid="unusual-line-length"><i></i>{t("edge.unusual")}</b>{/if}</span>
        <div class="unit"><input type="text" use:numeric={{ key: itemKey, value: lineLength(line), step: 0.01, min: 0,
            onchange: (v) => setLine({ length: v }),
            onclear: () => setLine({ length: null }) }} /><em>m</em></div>
      </label>
      {#if line.length != null}
        <button class="link field-note" onclick={() => setLine({ length: null })}>{t("manual.measured")}</button>
      {/if}
      </div>
      <label>
        <span>{t("manual.label")}</span>
        <input type="text" class="text" data-testid="manual-label" use:textfield={{ value: line.label ?? "", onchange: (v) => setLine({ label: v }) }} />
      </label>
      {#if COUNTED.has(line.code)}
      <label title={t("manual.materialHint")}>
        <span>{t("edge.material")}</span>
        <select data-testid="manual-material" value={line.material ?? 1} onchange={(e) => setLine({ material: +e.currentTarget.value })}>
          {#each materialIds(project) as m}<option value={m}>{materialName(project, m)}</option>{/each}
        </select>
      </label>
      {/if}
      <p class="tip field-note">{t(COUNTED.has(line.code) ? "manual.counted" : "manual.notCounted")}</p>
    {:else if face}
      <label>
        <span>{t("edge.pitch")}</span>
        <div class="unit"><input type="text" use:numeric={{ key: itemKey, value: face.pitch_deg, step: 0.5, min: 0, max: 89.9, onchange: (v) => setFace({ pitch_deg: v }) }} /><em>°</em></div>
      </label>
      <label>
        <span>{t("manual.label")}</span>
        <input type="text" class="text" data-testid="manual-label" use:textfield={{ value: face.label ?? "", onchange: (v) => setFace({ label: v }) }} />
      </label>
      <label title={t("edge.materialHint")}>
        <span>{t("edge.material")}</span>
        <select data-testid="manual-material" value={face.material ?? 1} onchange={(e) => setFace({ material: +e.currentTarget.value })}>
          {#each materialIds(project) as m}<option value={m}>{materialName(project, m)}</option>{/each}
        </select>
      </label>
      <p class="tip field-note">{t("manual.faceArea", { a: area === null ? "…" : m2(area), n: face.points.length })}</p>
    {/if}
    <div class="spacer"></div>
    {#if face && ontopart}
      <button class="btn sm" aria-disabled={busy} aria-busy={busy} onclick={() => !busy && ontopart?.()} title={t("manual.toPartHint")}><Icon name="house" size={15} />{t("manual.toPart")}</button>
    {/if}
    {@const del = t(sel.kind === "line" ? "manual.deleteLine" : "manual.deleteFace")}
    <button class="btn sm ghost danger" onclick={(e) => !pressTooSoon(shownAt, e.detail) && ondelete()} title={del}><Icon name="trash" size={15} />{del}</button>
  {/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 10px 14px;
    padding: 10px 14px 12px;
    background: var(--surface);
    border-top: 1px solid var(--border);
    min-height: 70px;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 4px;
    padding-right: 14px;
    border-right: 1px solid var(--border);
    align-self: stretch;
  }
  .which {
    display: flex;
    flex-direction: column;
    min-width: 92px;
    line-height: 1.25;
  }
  .which strong {
    font-size: 14px;
  }
  .which span {
    font-size: 12px;
    color: var(--text-3);
    white-space: nowrap;
  }
  label span {
    display: block;
    margin-bottom: 3px;
    font-size: 11.5px;
    color: var(--text-2);
    white-space: nowrap;
  }
  /* The unusual-value mark, as in the wall bar. */
  .mark {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 6px;
    font-weight: 600;
    color: var(--text);
  }
  .mark i {
    width: 6px;
    height: 6px;
    border-radius: 1px;
    background: var(--ai);
    flex: none;
  }
  select {
    height: 34px;
  }
  .unit {
    position: relative;
  }
  .unit input {
    width: 92px;
    padding-right: 24px;
  }
  .unit em {
    position: absolute;
    right: 9px;
    top: 8px;
    font-style: normal;
    color: var(--text-3);
    font-size: 13px;
  }
  .text {
    width: 120px;
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
    padding: 0;
  }
  .spacer {
    flex: 1;
  }
  .len {
    display: flex;
    align-items: flex-end;
    gap: 10px;
  }
  /* A low window (600x420): one line that scrolls sideways instead of three
     lines of which the last was cut (review UI-004). */
  @media (max-height: 640px) {
    .bar {
      flex-wrap: nowrap;
      overflow-x: auto;
      padding-bottom: 8px;
    }
    .bar > :global(*) {
      flex-shrink: 0;
    }
    .tip {
      white-space: nowrap;
    }
  }
  .danger {
    color: var(--danger);
  }
  .tip {
    margin: 0;
    font-size: 13px;
    color: var(--text-2);
  }
</style>
