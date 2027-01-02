<script lang="ts">
  // DACAD's dormer dialog (Gaubeneingabe, Ctrl+G): the type as picture
  // tiles, a plan and a side section with the values on them. The front
  // wall height is entered above the roof under the front, and the depth,
  // ridge and slope lengths follow from the roof's pitch (tectora-core
  // `edit::dormers::section`, mirrored in dormers.ts and parity-tested).
  import { onDestroy } from "svelte";
  import { api } from "./api";
  import { carryAlong } from "./carry";
  import { TARGET_MIN, eaveOutOfReach } from "./dormerreach";
  import { fronted, reshaped } from "./dormershape";
  import { numberLocale, t } from "./i18n.svelte";
  import { radiogroup } from "./tabs";
  import { materialIds, materialName } from "./materials";
  import { DORMER_KINDS, buildDormer, defaultParams, dormerSection, parseDormer, eaveFor, fitHalfHip, halfHipMax, solveDormer, type DormerKind, type DormerParams, type HostSlope, type SectionProblem, type SectionTarget } from "./dormers";
  import { MAX_ROUND_SEGMENTS } from "./roundroof";
  import { formatNumber, numeric } from "./numeric.svelte";
  import type { Placement, Project } from "./types";
  import PlaceFields from "./PlaceFields.svelte";
  import { notifyError, notifyRefusal } from "./notify.svelte";
  import { describeError, dormerRefusal, type Described } from "./errors";
  import { DORMER_OVERHANG, DORMER_WIDTH, OBJECT_SIZE_MAX, PITCH } from "./limits";

  let {
    project,
    params = $bindable(),
    track = (p: Promise<unknown>) => p,
    roofFailed = false,
    fresh = false,
    blocked = $bindable(null),
    notice = $bindable(null),
    index = null,
  }: {
    project: Project;
    /** The core gave no roof for a building of the job: no roof under the front is not "off the roof" (ERRU-006). */
    roofFailed?: boolean;
    /** The dormer being edited; the dialog's OK takes it from here. */
    params: DormerParams;
    /** Registers a placement in flight, so OK waits for it (review UI-001). */
    track?: (p: Promise<unknown>) => Promise<unknown>;
    /** A new dormer with the app's defaults: lowered once to fit below the ridge (UX-002). */
    fresh?: boolean;
    /** Why OK cannot store the dormer as it stands (a refused value, a front off the roof), else null (UI-102, UX-109). */
    blocked?: string | null;
    /** A warning OK does not wait for (the dormer rises above the roof), for the footer next to OK (UX-109). */
    notice?: string | null;
    /** The dormer's number in the job (null for a new one): an overlap with a tower's shaft it already had stays editable (r23 HUNT-2202). */
    index?: number | null;
  } = $props();
  // Set once the dialog is gone: a late answer then writes nothing.
  let closed = false;
  onDestroy(() => (closed = true));

  // The roof under the front: only where the front stands matters, so it is
  // asked again only when the start, direction or width change.
  let host = $state<HostSlope | null>(null);
  let hostReady = $state(false);
  /** Why the core could not say which roof is under the front (ERRU-006). */
  let hostError = $state<Described | null>(null);
  const hostKey = $derived(`${params.start.x}|${params.start.y}|${params.angle}|${params.width}`);
  let asked = 0;
  $effect(() => {
    void hostKey;
    const n = ++asked;
    const probe = { ...$state.snapshot(project), dormers: [buildDormer($state.snapshot(params) as DormerParams)] } as Project;
    // Tracked, so OK right after a width or position change waits for the answer (UX-109).
    void track(api.dormerHost(probe, 0).then(
      (h) => {
        if (n !== asked) return;
        host = h;
        hostReady = true;
        hostError = null;
      },
      (e) => {
        if (n !== asked) return;
        host = null;
        hostReady = true;
        hostError = describeError(e, "calc");
      },
    ));
  });

  // Where the dormer sits on its roof face (from the eave, from the sides),
  // asked of the core for the dormer as it is being edited.
  let placement = $state<Placement | null>(null);
  const placeKey = $derived(JSON.stringify(buildDormer($state.snapshot(params) as DormerParams)));
  let placeAsked = 0;
  $effect(() => {
    void placeKey;
    const n = ++placeAsked;
    api.itemPlacement(probeProject(), "dormer", 0).then(
      (p) => n === placeAsked && (placement = p),
      () => n === placeAsked && (placement = null),
    );
  });
  /** The job with only the dormer being edited (the others do not change where it sits). */
  function probeProject(): Project {
    return { ...$state.snapshot(project), dormers: [buildDormer($state.snapshot(params) as DormerParams)] } as Project;
  }
  /**
   * A distance typed: the core moves the dormer there (MCP place_item) and
   * the dialog takes it back. In turn, so the core places the dormer as the
   * values typed before left it (ERRUI-05).
   */
  function place(fromEave: number | null, fromLeft: number | null, fromRight: number | null) {
    return track(inTurn(() => placeNow(fromEave, fromLeft, fromRight)));
  }
  /** How often a distance is asked again because the dormer changed while the core answered. */
  const PLACE_TRIES = 4;
  /** Resolves to the reason when the core refused the distance, so the field shows the stored one again. */
  async function placeNow(fromEave: number | null, fromLeft: number | null, fromRight: number | null): Promise<string | undefined> {
    for (let tries = 0; tries < PLACE_TRIES; tries++) {
      // The eave that follows from a shape just chosen comes first.
      while (shaping) await shaping;
      if (closed) return;
      const from = stamp;
      try {
        const next = await api.placeItem(probeProject(), "dormer", 0, fromEave, fromLeft, fromRight);
        const d = next.dormers[0];
        if (!d || closed) return;
        // The app's own step (the defaults fitted below the ridge) came meanwhile.
        if (shaping || stamp !== from) continue;
        const q = parseDormer(d);
        if (q.kind === "general") return;
        params = { ...params, start: q.start, eave_height: q.eave_height };
        return;
      } catch (e) {
        if (closed) return;
        // A distance off the roof face is a refusal with its reason, as in
        // the editor's bars, not a failed calculation (ERR-003).
        const why = notifyRefusal(e, "place");
        if (!why) notifyError(e, "calc");
        return why ?? t("num.refused");
      }
    }
    return t("num.refused");
  }

  // How far the dormer as edited rises above the top of its roof: the core's
  // own plausibility check (`dormer_above_roof`) on the job with only this
  // dormer, asked while editing so the dialog says it before OK (UX-002).
  let aboveRoof = $state<number | null>(null);
  let aboveAsked = 0;
  /** The user changed a value: the defaults are no longer lowered for them. */
  let edited = false;
  let autoFitted = false;
  $effect(() => {
    void placeKey;
    const n = ++aboveAsked;
    api.calc(probeProject()).then(
      (r) => {
        if (n !== aboveAsked || closed) return;
        const w = r.parts.flatMap((p) => p.geometry.warnings ?? []).find((w) => w.kind === "dormer_above_roof");
        aboveRoof = w && Number.isFinite(w.value) && w.value > 0 ? w.value : null;
        fitDefault();
      },
      () => n === aboveAsked && (aboveRoof = null),
    );
  });
  /** A new dormer whose defaults run past the ridge is lowered by as much as
   *  it rises above it (its whole roof moves down with its eave), as long as
   *  the front wall keeps a height; once, and only before the user edits. */
  function fitDefault() {
    if (!fresh || edited || autoFitted || aboveRoof === null || !host || params.kind === "pointed") return;
    autoFitted = true;
    const lowest = eaveFor(params, host, { wall_height: 0 });
    const target = Math.round((params.eave_height - aboveRoof - 0.05) * 1000) / 1000;
    if (typeof lowest === "number" && Number.isFinite(target) && target >= lowest) params = { ...params, eave_height: target };
  }

  const sec = $derived(host ? dormerSection(params, host) : null);

  let problem = $state<SectionProblem | null>(null);

  const angleDeg = $derived(+(((params.angle * 180) / Math.PI + 360) % 360).toFixed(2));
  /** A shed dormer, or a trapezoid whose shed roof meets the roof before its cheeks close. */
  const shedTop = $derived(params.kind === "shed" || (params.kind === "trapezoid" && (sec?.back_width ?? 0) > 0));
  const hasRidge = $derived(!shedTop);

  function set(patch: Partial<DormerParams>) {
    edited = true;
    // A pitch typed is never changed by an answer still out.
    if (patch.front_pitch_deg !== undefined) frontAsked++;
    if (patch.eave_height !== undefined) forgetShape();
    const next = { ...params, ...patch };
    if (patch.kind && fronted(patch.kind) && !fronted(params.kind)) {
      next.front_pitch_deg = defaultParams(patch.kind, next.start, next.angle, next.eave_height).front_pitch_deg;
    }
    if (patch.kind === "half_hip") next.half_hip_height = fitHalfHip(next).half_hip_height;
    // A pointed dormer's eave lies on the roof (DACAD: Spitzgaube).
    if (next.kind === "pointed" && host) {
      const e = eaveFor(next, host, { wall_height: 0 });
      if (typeof e === "number") next.eave_height = e;
    }
    problem = null;
    // The fields hold storable values again: an earlier refusal no longer blocks OK.
    refusal = null;
    params = next;
  }

  /** Why the core refused the last pitch or eave typed (`check_dormer`), shown under the section. */
  let refusal = $state<string | null>(null);

  // What keeps OK from storing the dormer: the last typed value the core
  // refused (it is not in `params`), or a front that stands on no roof face
  // (the dormer would not count). A roof the core could not calculate is
  // not "off the roof" (ERRU-006).
  const offRoof = $derived(hostReady && !host && !hostError && !roofFailed);
  $effect(() => {
    blocked = refusal ?? (offRoof ? t("dormer.offRoof") : null);
  });
  // The section's notes scroll away at small window sizes: the footer repeats this one (UX-109).
  $effect(() => {
    notice = aboveRoof !== null ? t("dormer.aboveRoof", { v: fmt(aboveRoof, 2) }) : null;
  });

  /** The dormer as it stands: a field refused earlier is right again once another field's value was taken (UI-08). */
  const stamp = $derived(JSON.stringify(params));

  /**
   * Asks the core whether the dormer with `patch` can be stored (an eave
   * below the roof, a pitch under 2°: MATH-001, MATH-003) and only then
   * applies it; a refusal stays on the field with its reason.
   */
  const checked = (patch: Partial<DormerParams>, apply: () => void) => track(inTurn(() => checkedNow(patch, apply))) as Promise<true | string | false>;

  /**
   * The checks and the typed distances run one after another: each probes the dormer as the one
   * before left it. Run side by side, a width check sent while the segment
   * count's check was out probed the old count and let a combination the
   * core refuses through as accepted (TEST-506 item 8).
   */
  let checks: Promise<unknown> = Promise.resolve();
  /** Edits running or waiting in `checks`. */
  let queued = 0;
  function inTurn<T>(run: () => Promise<T>): Promise<T> {
    queued++;
    const p = checks.then(run);
    const done = () => void queued--;
    checks = p.then(done, done);
    return p;
  }
  /** An edit the core is not asked about: at once, or behind the edits still with the core, so the last value typed stays (ERRUI-05). */
  function put(apply: () => unknown): unknown {
    return queued ? track(inTurn(async () => (closed ? undefined : apply()))) : apply();
  }
  async function checkedNow(patch: Partial<DormerParams>, apply: () => void): Promise<true | string | false> {
    const now = $state.snapshot(params) as DormerParams;
    let next: DormerParams = { ...now, ...patch };
    // The whole job, as the save judges it: a new dormer comes last.
    const before = $state.snapshot(project) as Project;
    const at = index ?? before.dormers.length;
    try {
      // Judged with the eave it will have (R3-OBJ-03).
      if (patch.pitch_deg !== undefined || patch.front_pitch_deg !== undefined) next = await reshaped(before, shapeWas ?? now, next, shapeFront || patch.front_pitch_deg !== undefined);
      const d = buildDormer(next);
      const probe = { ...before, dormers: [...before.dormers.slice(0, at), d, ...before.dormers.slice(at + 1)] };
      if (index !== null && before.dormers[at]) d.host_wall = await api.hostWallAfter(before.dormers[at], d);
      if (index !== null) await carryAlong(before, probe, at);
      await api.checkDormer(probe, at, index === null ? null : before);
    } catch (e) {
      if (closed) return false;
      const why = dormerRefusal(e);
      if (why === null) {
        notifyError(e, "calc");
        return false;
      }
      refusal = why;
      return why;
    }
    if (closed) return false;
    refusal = null;
    apply();
    return true;
  }

  /**
   * OK's last word: the core checks the dormer as it stands, so a value that
   * got in without its own check (a kind or shape change, a width that
   * makes a round dormer's segments too flat) never reaches the job (UI-203).
   * Resolves to true when it can be stored; a refusal blocks OK with its reason.
   */
  export async function finalCheck(): Promise<boolean> {
    const r = await inTurn(() => checkedNow({}, () => {}));
    return r === true;
  }

  /** A field typed again after a refusal: its reason no longer blocks OK; OK checks once more (UI-207). */
  function oninput() {
    if (refusal !== null) refusal = null;
  }

  /** The dormer before the shape edits the core has not answered yet, and whether one of them was its front pitch. */
  let shapeWas: DormerParams | null = null;
  let shapeFront = false;
  let shapeAsked = 0;
  /** The core's answer to the last shape edit, while it is out. */
  let shaping: Promise<void> | null = null;
  function forgetShape() {
    shapeAsked++;
    shapeWas = null;
    shapeFront = false;
  }
  /** Changes the shape; the front wall keeps its height, and the core says which eave and front pitch follow, as in the bar and MCP update_dormer. */
  function setShape(patch: Partial<DormerParams>) {
    shapeWas ??= $state.snapshot(params) as DormerParams;
    if (patch.front_pitch_deg !== undefined) shapeFront = true;
    else if (patch.kind) shapeFront = false;
    set(patch);
    const p = followShape(shapeWas).finally(() => {
      if (shaping === p) shaping = null;
    });
    shaping = p;
    void track(p);
  }
  async function followShape(was: DormerParams) {
    const n = ++shapeAsked;
    try {
      const { eave_height, front_pitch_deg } = await reshaped($state.snapshot(project) as Project, was, $state.snapshot(params) as DormerParams, shapeFront);
      if (closed || n !== shapeAsked) return;
      params = { ...params, eave_height, front_pitch_deg };
      forgetShape();
    } catch (e) {
      if (closed || n !== shapeAsked) return;
      forgetShape();
      notifyError(e, "calc");
    }
  }

  let frontAsked = 0;
  /** The usual front pitch of a kind just chosen gives way to the one the core says the roof carries (MCP add_dormer), the front wall kept. */
  async function suitFront() {
    const n = ++frontAsked;
    const { kind, front_pitch_deg } = params;
    try {
      const deg = await api.dormerFrontPitch($state.snapshot(project) as Project, $state.snapshot(params) as DormerParams, null, sec ? Math.max(0, sec.wall_height) : null);
      if (closed || n !== frontAsked || params.kind !== kind || deg === front_pitch_deg) return;
      setShape({ front_pitch_deg: deg });
    } catch (e) {
      if (!closed && n === frontAsked) notifyError(e, "calc");
    }
  }

  /** Resolves to the field's range when the eave would leave the core's (FIELD-04). */
  function setBy(target: SectionTarget): string | undefined {
    if (!host) return;
    const far = eaveOutOfReach(params, host, target);
    if (far) return far;
    const e = eaveFor(params, host, target);
    if (typeof e === "number") {
      edited = true;
      problem = null;
      forgetShape();
      params = { ...params, eave_height: e };
    } else {
      problem = e;
    }
  }

  /** A trapezoid's back width sets its cheek pitch; the front wall keeps its height. */
  function setBackWidth(width: number) {
    if (!host || !sec) return;
    const q = solveDormer(params, host, { wall_height: Math.max(0, sec.wall_height) }, width);
    if (typeof q === "string") {
      problem = q;
    } else {
      problem = null;
      params = q;
    }
  }

  function reset() {
    const d = defaultParams(params.kind, params.start, params.angle, params.eave_height);
    forgetShape();
    params = { ...d, material: params.material };
    problem = null;
    if (host && params.kind !== "pointed") setBy({ wall_height: 1 });
    else if (host) set({});
    if (fronted(params.kind)) void track(suitFront());
  }

  const mm = (v: number | null | undefined) => (v === null || v === undefined ? 0 : Math.round(v * 1000) / 1000);
  const fmt = (v: number | null | undefined, digits = 3) => (v === null || v === undefined ? "–" : formatNumber(v, numberLocale(), digits));

  // Tile pictures: the dormer's front as a roofer draws it, 40 × 30.
  const TILE: Record<string, string> = {
    gable: "M8 28V14L20 4L32 14V28Z",
    pointed: "M4 28L20 6L36 28Z",
    hip: "M8 28V14L20 5L32 14V28ZM8 14H32M20 5L14 14M20 5L26 14",
    half_hip: "M8 28V12L14 6L26 6L32 12V28ZM14 6L20 2L26 6",
    shed: "M8 28V12L32 6V28Z",
    trapezoid: "M8 28V14L14 6H26L32 14V28Z",
    round: "M8 28V16A12 12 0 0 1 32 16V28Z",
  };
</script>

<div class="dlg" {oninput}>
  <div class="kinds" role="radiogroup" use:radiogroup aria-label={t("dormer.kind")}>
    {#each DORMER_KINDS as k}
      <button
        class="kind"
        class:on={params.kind === k}
        role="radio"
        aria-checked={params.kind === k}
        onclick={() => put(() => setShape({ kind: k }))}
      >
        <svg viewBox="0 0 40 30" aria-hidden="true"><path d={TILE[k]} /><line x1="2" y1="28.5" x2="38" y2="28.5" /></svg>
        <span>{t(`dormer.${k}`)}</span>
      </button>
    {/each}
  </div>

  <div class="views">
    <!-- Plan: the front at the bottom, the dormer runs up into the roof. -->
    <figure class="view">
      <figcaption>{t("dormer.plan")}</figcaption>
      <svg viewBox="0 0 300 220" aria-hidden="true">
        <rect class="roof" x="0" y="0" width="300" height="220" />
        {#if params.kind === "shed"}
          <path class="dormer" d="M80 175V45H220V175" />
        {:else}
          <path class="dormer" d="M80 175V45H220V175" />
          {#if params.kind === "trapezoid"}
            <path class="line" d="M80 175L118 45M220 175L182 45" />
            <path class="dim" d="M118 30H182M118 24V36M182 24V36" />
          {:else if params.kind === "hip" || params.kind === "half_hip"}
            <path class="line" d="M80 175L150 125L220 175M150 125V45" />
          {:else}
            <path class="line" d="M150 175V45" />
          {/if}
        {/if}
        <line class="front" x1="80" y1="175" x2="220" y2="175" />
        <path class="dim" d="M80 198H220M80 192V204M220 192V204" />
        <path class="dim" d="M56 175V45M50 175H62M50 45H62" />
        <path class="dim" d="M220 110H244" />
      </svg>
      <label class="f" style="left:50%;top:84%" title={t("dormer.width")}>
        <input aria-label={t("dormer.width")} type="text" use:numeric={{ accepted: stamp, value: params.width, step: 0.05, min: DORMER_WIDTH.min, max: OBJECT_SIZE_MAX, onchange: (v) => checked({ width: v }, () => setShape({ width: v })) }} /><em>m</em>
      </label>
      <label class="f" style="left:10%;top:50%" title={t("dormer.depth")}>
        <input aria-label={t("dormer.depth")} type="text" disabled={!sec || params.kind === "pointed"} use:numeric={{ accepted: stamp, value: mm(sec?.depth), step: 0.05, min: TARGET_MIN.depth, onchange: (v) => put(() => setBy({ depth: v })) }} /><em>m</em>
      </label>
      <label class="f" style="left:88%;top:50%" title={t("dormer.sideOverhang")}>
        <input aria-label={t("dormer.sideOverhang")} type="text" use:numeric={{ accepted: stamp, value: params.side_overhang, step: 0.05, min: DORMER_OVERHANG.min, max: DORMER_OVERHANG.max, onchange: (v) => put(() => setShape({ side_overhang: v })) }} /><em>m</em>
      </label>
      {#if params.kind === "trapezoid"}
        <label class="f" style="left:50%;top:7%" title={t("dormer.backWidth")}>
          <input aria-label={t("dormer.backWidth")} type="text" disabled={!sec || sec.back_width === null} use:numeric={{ accepted: stamp, value: mm(sec?.back_width), step: 0.05, min: 0.01, onchange: (v) => put(() => setBackWidth(v)) }} /><em>m</em>
        </label>
      {/if}
      {#if params.kind === "round"}
        <label class="f" style="left:50%;top:22%" title={t("round.segments")}>
          <input aria-label={t("round.segments")} type="text" use:numeric={{ accepted: stamp, value: params.segments, step: 1, integer: true, min: 0, max: MAX_ROUND_SEGMENTS, onchange: (v) => checked({ segments: Math.round(v) }, () => setShape({ segments: Math.round(v) })) }} />
        </label>
      {:else}
        <label class="f" style="left:50%;top:{params.kind === "trapezoid" ? 40 : 22}%" title={params.kind === "shed" ? t("dormer.frontPitch") : params.kind === "trapezoid" ? t("dormer.cheekPitch") : t("edge.pitch")}>
          {#if params.kind === "shed"}
            <input aria-label={t("dormer.frontPitch")} type="text" use:numeric={{ accepted: stamp, value: params.front_pitch_deg, step: 1, min: PITCH.min, max: PITCH.max, onchange: (v) => checked({ front_pitch_deg: v }, () => setShape({ front_pitch_deg: v })) }} /><em>°</em>
          {:else}
            <input aria-label={params.kind === "trapezoid" ? t("dormer.cheekPitch") : t("edge.pitch")} type="text" use:numeric={{ accepted: stamp, value: params.pitch_deg, step: 1, min: PITCH.min, max: PITCH.max, onchange: (v) => checked({ pitch_deg: v }, () => setShape({ pitch_deg: v })) }} /><em>°</em>
          {/if}
        </label>
      {/if}
      {#if params.kind === "trapezoid"}
        <label class="f" style="left:50%;top:62%" title={t("dormer.frontPitch")}>
          <input aria-label={t("dormer.frontPitch")} type="text" use:numeric={{ accepted: stamp, value: params.front_pitch_deg, step: 1, min: PITCH.min, max: PITCH.max, onchange: (v) => checked({ front_pitch_deg: v }, () => setShape({ front_pitch_deg: v })) }} /><em>°</em>
        </label>
      {/if}
      {#if params.kind === "half_hip"}
        <label class="f" style="left:36%;top:64%" title={t("dormer.halfHipHeight")}>
          <input aria-label={t("dormer.halfHipHeight")} type="text" use:numeric={{ accepted: stamp, value: params.half_hip_height, step: 0.05, min: 0.05, max: halfHipMax(params), onchange: (v) => put(() => setShape({ half_hip_height: v })) }} /><em>m</em>
        </label>
        <label class="f" style="left:64%;top:64%" title={t("edge.halfHipPitch")}>
          <input aria-label={t("edge.halfHipPitch")} type="text" use:numeric={{ accepted: stamp, value: params.half_hip_pitch_deg, step: 1, min: PITCH.min, max: PITCH.max, onchange: (v) => checked({ half_hip_pitch_deg: v }, () => setShape({ half_hip_pitch_deg: v })) }} /><em>°</em>
        </label>
      {/if}
    </figure>

    <!-- Section: the front on the left, the roof rising to the right. -->
    <figure class="view">
      <figcaption>{t("dormer.sectionView")}</figcaption>
      <svg viewBox="0 0 300 220" aria-hidden="true">
        <line class="host" x1="20" y1="205" x2="280" y2="35" />
        {#if shedTop}
          <line class="front" x1="80" y1="166" x2="80" y2="110" />
          <line class="dormer-top" x1="80" y1="110" x2="250" y2="55" />
          <path class="dim" d="M80 182H250M250 55V182" />
        {:else}
          <line class="front" x1="80" y1="166" x2="80" y2="110" />
          {#if params.kind === "hip" || params.kind === "trapezoid" || params.kind === "half_hip"}
            <path class="dormer-top" d={params.kind === "half_hip" ? "M80 110V96L112 72H230" : "M80 110L112 72H230"} />
          {:else}
            <path class="dormer-top" d="M80 110V72H230" />
          {/if}
          <path class="dim" d="M80 182H230M230 72V182" />
        {/if}
        <path class="dim arc" d="M48 205A30 30 0 0 0 46 186" />
      </svg>
      <label class="f" style="left:13%;top:36%" title={t("dormer.frontOverhang")}>
        <input aria-label={t("dormer.frontOverhang")} type="text" use:numeric={{ accepted: stamp, value: params.overhang, step: 0.05, min: DORMER_OVERHANG.min, max: DORMER_OVERHANG.max, onchange: (v) => put(() => setShape({ overhang: v })) }} /><em>m</em>
      </label>
      <label class="f" style="left:22%;top:63%" title={t("dormer.wallHeight")}>
        <input aria-label={t("dormer.wallHeight")} type="text" disabled={!host || params.kind === "pointed"} use:numeric={{ accepted: stamp, value: mm(sec?.wall_height), step: 0.05, min: TARGET_MIN.wall_height, onchange: (v) => put(() => setBy({ wall_height: v })) }} /><em>m</em>
      </label>
      {#if hasRidge}
        <label class="f" style="left:56%;top:25%" title={t("dormer.ridgeLength")}>
          <input aria-label={t("dormer.ridgeLength")} type="text" disabled={!sec?.ridge_length && sec?.ridge_length !== 0} use:numeric={{ accepted: stamp, value: mm(sec?.ridge_length), step: 0.05, min: TARGET_MIN.ridge_length, onchange: (v) => put(() => setBy({ ridge_length: v })) }} /><em>m</em>
        </label>
      {/if}
      <output class="ro" style="left:55%;top:91%" title={t("dormer.depth")}>{fmt(sec?.depth)} m</output>
      <output class="ro" style="left:{hasRidge ? 80 : 88}%;top:58%" title={t("dormer.topHeight")}>{fmt(sec?.top_height)} m</output>
      <output class="ro" style="left:{hasRidge ? 52 : 62}%;top:{hasRidge ? 62 : 52}%" title={t("dormer.hostLength")}>{fmt(sec?.host_length)} m</output>
      <output class="ro" style="left:20%;top:88%" title={t("dormer.hostPitch")}>{fmt(sec?.host_pitch_deg, 2)}°</output>
    </figure>
  </div>

  <dl class="facts">
    <div><dt>{t("dormer.hostPitch")}</dt><dd>{fmt(sec?.host_pitch_deg, 2)}°</dd></div>
    <div><dt>{t("dormer.depth")}</dt><dd>{fmt(sec?.depth)} m</dd></div>
    {#if hasRidge}<div><dt>{t("dormer.ridgeLength")}</dt><dd>{fmt(sec?.ridge_length)} m</dd></div>{/if}
    {#if params.kind === "trapezoid"}<div><dt>{t("dormer.backWidth")}</dt><dd>{fmt(sec?.back_width)} m</dd></div>{/if}
    <div><dt>{shedTop ? t("dormer.roofLength") : t("dormer.cheekLength")}</dt><dd>{fmt(params.kind === "round" ? null : sec?.roof_length)} m</dd></div>
    <div><dt>{t("dormer.hostLength")}</dt><dd>{fmt(sec?.host_length)} m</dd></div>
    <div><dt>{t("dormer.topHeight")}</dt><dd>{fmt(sec?.top_height)} m</dd></div>
  </dl>

  {#if hostReady && hostError}
    <p class="note" role="alert" data-testid="dormer-host-error"><i></i><code>{hostError.code}</code> {hostError.message}</p>
  {:else if hostReady && !host && roofFailed}
    <p class="note" role="status" data-testid="dormer-roof-failed"><i></i>{t("dormer.roofNotCalculated")}</p>
  {:else if hostReady && !host}
    <p class="note" role="status"><i></i>{t("dormer.offRoof")}</p>
  {:else if sec && sec.depth === null}
    <p class="note" role="status"><i></i>{t("dormer.noDepth")}</p>
  {/if}
  {#if problem}
    <p class="note" role="alert"><i></i><code>{problem}</code> {t(`dormer.err.${problem}`)}</p>
  {/if}
  {#if refusal}
    <p class="note" role="alert" data-testid="dormer-refusal"><i></i>{refusal}</p>
  {/if}
  {#if aboveRoof !== null}
    <p class="note" role="alert" data-testid="dormer-above-roof"><i></i><code>dormer_above_roof</code> {t("dormer.aboveRoof", { v: fmt(aboveRoof, 2) })}</p>
  {/if}

  <!-- The same groups as the object dialogs: on the roof, eave and covering, in plan. -->
  <div class="groups">
    <section class="obj-grp" role="group" aria-labelledby="dormer-dlg-roof">
      <h4 class="obj-cap" id="dormer-dlg-roof">{t("place.title")}</h4>
      <div class="row">
        {#if placement}
          <PlaceFields {placement} onplace={place} width={116} />
        {:else if hostReady}
          <span class="muted">{t("place.offRoof")}</span>
        {/if}
      </div>
    </section>
    <section class="obj-grp" role="group" aria-labelledby="dormer-dlg-eave">
      <h4 class="obj-cap" id="dormer-dlg-eave">{t("dormer.grpEave")}</h4>
      <div class="row">
        <label>
          <span>{t("dormer.eaveAbs")}</span>
          <div class="unit"><input type="text" disabled={params.kind === "pointed" && !!host} use:numeric={{ accepted: stamp, value: params.eave_height, step: 0.05, onchange: (v) => checked({ eave_height: v }, () => set({ eave_height: v })) }} /><em>m</em></div>
        </label>
        <label>
          <span>{t("edge.material")}</span>
          <select value={params.material} onchange={(e) => { const material = +e.currentTarget.value; put(() => set({ material })); }}>
            {#each materialIds(project) as m}
              <option value={m}>{materialName(project, m)}</option>
            {/each}
          </select>
        </label>
      </div>
    </section>
    <section class="obj-grp" role="group" aria-labelledby="dormer-dlg-plan">
      <h4 class="obj-cap" id="dormer-dlg-plan">{t("place.plan")}</h4>
      <div class="row">
        <label>
          <span>X</span>
          <div class="unit"><input type="text" use:numeric={{ accepted: stamp, value: params.start.x, step: 0.05, onchange: (v) => put(() => set({ start: { ...params.start, x: v } })) }} /><em>m</em></div>
        </label>
        <label>
          <span>Y</span>
          <div class="unit"><input type="text" use:numeric={{ accepted: stamp, value: params.start.y, step: 0.05, onchange: (v) => put(() => set({ start: { ...params.start, y: v } })) }} /><em>m</em></div>
        </label>
        <label>
          <span>{t("edge.direction")}</span>
          <div class="unit"><input type="text" use:numeric={{ accepted: stamp, value: angleDeg, step: 1, onchange: (v) => put(() => set({ angle: (v * Math.PI) / 180 })) }} /><em>°</em></div>
        </label>
      </div>
    </section>
    <button class="btn reset" onclick={() => put(reset)}>{t("dormer.reset")}</button>
  </div>
</div>

<style>
  .dlg {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .kinds {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 6px;
  }
  .kind {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 6px 4px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
    color: var(--text-2);
    font-size: 11.5px;
    line-height: 1.2;
    text-align: center;
    cursor: pointer;
  }
  .kind svg {
    width: 40px;
    height: 30px;
  }
  .kind path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linejoin: round;
  }
  .kind line {
    stroke: var(--text-3);
  }
  .kind.on {
    border-color: var(--accent);
    color: var(--text);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .kind.on path {
    stroke: var(--accent);
  }
  .views {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .view {
    position: relative;
    margin: 0;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface-2);
    aspect-ratio: 300 / 220;
  }
  .view svg {
    width: 100%;
    height: 100%;
    display: block;
  }
  figcaption {
    position: absolute;
    left: 8px;
    top: 6px;
    font-size: 11.5px;
    color: var(--text-3);
  }
  .roof {
    fill: none;
  }
  .dormer,
  .front,
  .dormer-top {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
  }
  .front {
    stroke: var(--text);
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.2;
    stroke-dasharray: 5 3;
  }
  .host {
    stroke: var(--text-2);
    stroke-width: 1.6;
  }
  .dim {
    fill: none;
    stroke: var(--text-3);
    stroke-width: 1;
  }
  .f,
  .ro {
    position: absolute;
    transform: translate(-50%, -50%);
  }
  /* Wide enough for five digits with the ▲▼ buttons ("4,928", "12,345"). */
  .f input {
    width: 108px;
    height: 32px;
    padding: 0 22px 0 8px;
    font-size: 14px;
    font-variant-numeric: tabular-nums;
  }
  .f em {
    position: absolute;
    right: 8px;
    top: 8px;
    font-style: normal;
    color: var(--text-3);
    font-size: 12px;
  }
  .ro {
    padding: 3px 8px;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--surface);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
    white-space: nowrap;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 18px;
    margin: 0;
    font-size: 13.5px;
  }
  .facts div {
    display: flex;
    gap: 6px;
  }
  .facts dt {
    color: var(--text-3);
  }
  .facts dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  .note {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .note i {
    width: 8px;
    height: 8px;
    flex: none;
    background: var(--text-3);
  }
  .note[role="alert"] i {
    background: var(--danger);
  }
  .note code {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 12px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 10px 12px;
  }
  .row label span {
    display: block;
    margin-bottom: 3px;
    font-size: 11.5px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .unit {
    position: relative;
    display: inline-block;
  }
  .unit input {
    width: 116px;
    padding-right: 24px;
    font-variant-numeric: tabular-nums;
  }
  .unit em {
    position: absolute;
    right: 8px;
    top: 8px;
    font-style: normal;
    color: var(--text-3);
    font-size: 13px;
  }
  select {
    height: 34px;
  }
  /* Captions on one line; Defaults stands level with the fields' boxes of
     its line (app.css, field rows), also after the groups wrap. */
  .groups {
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
    gap: 14px 32px;
  }
  .groups .obj-cap {
    margin: 0 0 6px;
  }
  .reset {
    align-self: flex-end;
    margin-left: auto;
  }
  .muted {
    align-self: center;
    font-size: 12.5px;
    color: var(--text-3);
  }
  @media (max-width: 720px) {
    .kinds {
      grid-template-columns: repeat(4, 1fr);
    }
    .views {
      grid-template-columns: 1fr;
    }
  }
</style>
