<script lang="ts">
  // Job library (design manager): all roofs the user has made, with job
  // data, status filters, sorting, a detail pane and the example gallery.
  import { open } from "@tauri-apps/plugin-dialog";
  import Icon from "./Icon.svelte";
  import LanguagePicker from "./LanguagePicker.svelte";
  import ReportButton from "./ReportButton.svelte";
  import { openReportList } from "./reportqueue";
  import Logo from "./Logo.svelte";
  import NewJob from "./NewJob.svelte";
  import PlanThumb from "./PlanThumb.svelte";
  import ProjectCard from "./ProjectCard.svelte";
  import { api } from "./api";
  import { cardArea, cardAreaNote, cardRoof, m2, relativeTime } from "./format";
  import { listedArea, offerDiffers, storedArea, storedAreaHint } from "./offer";
  import { numberLocale, t } from "./i18n.svelte";
  import { actorLabel, actorName, entryText, isFresh, live, liveText } from "./live.svelte";
  import { describeBroken, describeError, toAppError, type Action } from "./errors";
  import { fold, searchWords } from "./fold";
  import { foreignSentences, type Foreign } from "./foreign";
  import { dismiss, notify, notifyError, notifyWarning } from "./notify.svelte";
  import { takeDeleted } from "./deleted";
  import UpdateBanner from "./UpdateBanner.svelte";
  import { prefs, savePrefs } from "./settings.svelte";
  import { hscroll } from "./hscroll";
  import { onMount, tick } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import { firstPress } from "./dblclick";
  import { exclusive } from "./inflight";
  import { sequence } from "./latest";
  import { keptYear, libraryView as view, neighbours, shownQuery, type Filter, type SortKey } from "./libraryView.svelte";
  import type { BrokenFile, ExampleInfo, ProjectSummary, TrashEntry } from "./types";
  import { JOB_STATUSES, isAi } from "./types";

  let {
    projects,
    examples,
    dir,
    onopen,
    onchanged,
    broken = [],
    foreign = [],
    unread = null,
    onconnect,
    onsettings,
  }: {
    projects: ProjectSummary[];
    examples: ExampleInfo[];
    dir: string;
    onopen: (id: string) => void;
    /** The library changed: list it again; settles with the answer. */
    onchanged: () => void | Promise<void>;
    /** Project files in the folder that could not be read. */
    broken?: BrokenFile[];
    /** What in the library's own folders blocks work (UX-601, ARCH-701). */
    foreign?: Foreign[];
    /** Why the jobs folder could not be read just now; `projects` is then the last list that could. */
    unread?: unknown;
    onconnect: () => void;
    onsettings: () => void;
  } = $props();

  let newJob = $state<{ example: string | null; from?: string } | null>(null);
  const yearOf = (ms: number) => new Date(ms).getFullYear();
  const years = $derived([...new Set(projects.map((p) => yearOf(p.modified_ms)))].sort((a, b) => b - a));
  $effect.pre(() => {
    view.year = keptYear(view.year, years);
  });

  // The core's folding (library::fold), so the MCP search and this one find the same jobs.
  const norm = fold;
  const counts = $derived.by(() => {
    const c: Record<string, number> = { all: projects.length, ai: 0, review: 0 };
    for (const s of JOB_STATUSES) c[s] = 0;
    for (const p of projects) {
      c[p.job.status] = (c[p.job.status] ?? 0) + 1;
      // One rule for "changed by AI", the core's (UX-806).
      if (p.changed_by_ai) c.ai++;
      // The banner's check, from the core (UX-2003).
      if (p.review_pending || p.review_unread) c.review++;
    }
    return c;
  });

  const rows = $derived.by(() => {
    // Every word must appear somewhere (same rule as the MCP search).
    const words = searchWords(norm(view.query));
    const list = projects.filter((p) => {
      if (view.year !== null && yearOf(p.modified_ms) !== view.year) return false;
      if (view.filter === "ai" && !p.changed_by_ai) return false;
      if (view.filter === "review" && !p.review_pending && !p.review_unread) return false;
      if (view.filter !== "all" && view.filter !== "ai" && view.filter !== "review" && view.filter !== "examples" && view.filter !== "trash" && p.job.status !== view.filter) return false;
      if (!words.length) return true;
      const hay = norm([p.name, p.job.number, p.job.customer, p.job.address, p.notes].join("\n"));
      return words.every((w) => hay.includes(w));
    });
    const key = (p: ProjectSummary): string | number =>
      view.sort.key === "modified" ? p.modified_ms
      : view.sort.key === "area" ? listedArea(p)
      : view.sort.key === "name" ? norm(p.name)
      : view.sort.key === "number" ? norm(p.job.number)
      : norm(p.job.customer);
    return [...list].sort((a, b) => {
      const x = key(a);
      const y = key(b);
      const r = x < y ? -1 : x > y ? 1 : 0;
      return view.sort.desc ? -r : r;
    });
  });
  const selected = $derived(rows.find((p) => p.id === view.selectedId) ?? null);

  /**
   * Where the selection and the focus go once the list shows an action's
   * outcome (HOME-15): the first of `ids` that is listed. The listing's
   * answer can come after the action's own, so this waits for it; anything
   * the user selects meanwhile ends the wait.
   */
  interface Landing {
    ids: string[];
    /** Select it too; the wait then lasts until the job is in the library. */
    select?: boolean;
    focus?: boolean;
    /** Wait until this job is out of the list. */
    without?: string;
  }
  let landing = $state.raw<Landing | null>(null);
  /** The row the focus was put on without selecting it. */
  let landed = $state<string | null>(null);

  // Back from a job: that job is selected, when it is still there.
  function cameBack() {
    // The examples and the trash are not filters of the jobs: back to all.
    if (view.filter === "examples" || view.filter === "trash") Object.assign(view, { filter: "all", scroll: 0 });
    if (view.opened) landing = { ids: [view.opened], select: true };
    view.opened = null;
  }
  cameBack();

  $effect(() => {
    const l = landing;
    if (!l || unread) return;
    if (l.without && projects.some((p) => p.id === l.without)) return;
    if (l.select && !projects.some((p) => p.id === l.ids[0])) return;
    landing = null;
    const to = l.ids.find((id) => rows.some((p) => p.id === id)) ?? null;
    if (l.select && to) view.selectedId = to;
    if (l.focus) void focusJob(to);
  });
  // A job the filter or the search hides is not selected any more: the
  // detail pane must not offer to delete what the list does not show (HOME-10).
  $effect(() => {
    if (view.selectedId && !unread && !rows.some((p) => p.id === view.selectedId)) view.selectedId = null;
  });

  /** The user selects a row. */
  function pick(id: string) {
    landing = null;
    view.selectedId = id;
  }

  function openJob(id: string) {
    view.opened = id;
    // A scroll just before the press may have sent no event yet.
    if (mainEl) view.scroll = mainEl.scrollTop;
    onopen(id);
  }

  /** Whether the focus was lost with the control that had it (`from`): only then may it be moved. */
  function focusLost(from: Element | null = null): boolean {
    const now = document.activeElement;
    return !now || now === document.body || now === from;
  }

  /** The focus on a job's row or card; without one, on the first, or on the search field. */
  async function focusJob(id: string | null) {
    landed = id;
    await tick();
    if (!focusLost(acted)) return;
    const jobs = [...(mainEl?.querySelectorAll<HTMLElement>("[data-id]") ?? [])];
    const at = jobs.find((el) => el.dataset.id === id) ?? jobs[0];
    (at?.matches("tr") ? at : (at?.querySelector<HTMLElement>("button") ?? searchEl))?.focus();
  }
  /** The control whose press started the last action; it may still have the focus. */
  let acted: Element | null = null;

  let mainEl: HTMLElement | undefined = $state();
  let searchEl: HTMLInputElement | undefined = $state();
  let trashEl: HTMLButtonElement | undefined = $state();
  onMount(() => {
    if (mainEl) mainEl.scrollTop = view.scroll;
  });

  /** The list row that takes the Tab stop: the selected one, else the one an action put the focus on, else the first. */
  const focusId = $derived([view.selectedId, landed].find((id) => rows.some((p) => p.id === id)) ?? rows[0]?.id ?? null);
  const filterLabel = $derived(view.filter === "all" ? t("lib.all") : view.filter === "ai" ? t("lib.byAi") : view.filter === "review" ? t("lib.waitsReview") : view.filter === "examples" ? t("home.examples") : t(`status.${view.filter}`));
  let tbody: HTMLElement | undefined = $state();
  /** The row a double click's first press selected; the detail pane may move the rows before the second (UI-008). */
  const rowPress = firstPress<string>();

  /** Keyboard in the list: arrows / Home / End move the selection, Enter opens. */
  async function onrowkey(e: KeyboardEvent, p: ProjectSummary) {
    if (e.target !== e.currentTarget || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === "Enter") {
      e.preventDefault();
      // Not the Enter still held down from the button that put the focus here.
      if (!e.repeat) openJob(p.id);
      return;
    }
    const i = rows.findIndex((r) => r.id === p.id);
    const j =
      e.key === "ArrowDown" ? Math.min(rows.length - 1, i + 1)
      : e.key === "ArrowUp" ? Math.max(0, i - 1)
      : e.key === "Home" ? 0
      : e.key === "End" ? rows.length - 1
      : -1;
    if (j < 0) return;
    e.preventDefault();
    pick(rows[j].id);
    await tick();
    tbody?.querySelectorAll<HTMLElement>("tr")[j]?.focus();
  }

  function pitchText(r: [number, number] | null): string {
    if (!r) return "—";
    const f = (x: number) => x.toLocaleString(numberLocale(), { maximumFractionDigits: 1 });
    return Math.abs(r[1] - r[0]) < 0.05 ? `${f(r[0])}°` : `${f(r[0])}–${f(r[1])}°`;
  }

  /** The sort state of a column header for assistive technology (UI-003 r1); none on the others. */
  const ariaSort = (key: string): "ascending" | "descending" | undefined =>
    view.sort.key === key ? (view.sort.desc ? "descending" : "ascending") : undefined;

  function sortBy(key: SortKey) {
    view.sort = view.sort.key === key ? { key, desc: !view.sort.desc } : { key, desc: key === "modified" || key === "area" };
  }

  let showBroken = $state(false);
  let showForeign = $state(false);
  /** A job's name for its id, for the note about one job's entry. */
  const jobName = (id: string) => projects.find((p) => p.id === id)?.name || id;
  /**
   * The list again when the window gets the focus back: the user may have
   * moved a blocking entry away in the file manager, and the folder watcher
   * only sees job files (audit 2026-11-22 UX-701).
   */
  let focusedAt = 0;
  function onwindowfocus() {
    if (Date.now() - focusedAt < 1000) return;
    focusedAt = Date.now();
    onchanged();
  }

  async function run<T>(action: Action, fn: () => Promise<T>): Promise<T | undefined> {
    try {
      return await fn();
    } catch (e) {
      notifyError(e, action);
    }
  }

  /** Adds a job from a .tectorajob bundle or a .tectora file; one at a time (HOME-23). */
  const importJob = exclusive(async () => {
    const path = await run("import", () =>
      open({ multiple: false, filters: [{ name: "Tectora", extensions: ["tectorajob", "tectora"] }] }),
    );
    if (typeof path !== "string") return;
    const got = await run("import", () => api.importJob(path));
    if (got) {
      // The same job imported again is a named copy; say so (r24 UX-2306),
      // naming the number only when the job has one (r25 owner decision 6).
      if (got.copy_of) {
        const key = got.number ? "home.importedCopy" : "home.importedCopyNoNumber";
        notify({ kind: "info", title: t(key, { name: got.name }) });
      }
      // The job added has nothing left to say it when it opens (INP-003).
      for (const w of got.load_warnings ?? []) notifyWarning(w, t("snap.titleOf", { name: got.name }));
      onchanged();
      openJob(got.id);
    }
  });

  /** Jobs with a delete or duplicate under way: a double click must not
   *  make two copies, or ask twice and then fail (UI-018). */
  // A set, not a plain object: a job id such as "constructor" must not find
  // Object.prototype's member and look busy for good (ARCH-1301).
  const busy = new SvelteSet<string>();

  async function once(id: string, f: () => Promise<void>) {
    if (busy.has(id)) return;
    busy.add(id);
    try {
      await f();
    } finally {
      busy.delete(id);
    }
  }

  /** The focus back on `el` once it can take it again (a button is disabled while its action runs). */
  async function giveBack(el: Element | null) {
    // After `once` has let the button go.
    await new Promise((r) => setTimeout(r));
    await tick();
    if (el instanceof HTMLElement && el.isConnected && focusLost()) el.focus();
  }

  const remove = (p: ProjectSummary) =>
    once(p.id, async () => {
      // Tauri's dialog plugin replaces window.confirm with an async version
      // (a Promise is always truthy), so the answer must be awaited.
      const from = document.activeElement;
      if (!(await confirm(t("home.confirmDelete", { name: p.name })))) {
        void giveBack(from);
        return;
      }
      acted = from;
      const next = neighbours(rows.map((r) => r.id), p.id);
      const gone = await run("delete", () => api.deleteProject(p.id));
      if (view.selectedId === p.id) view.selectedId = null;
      // Refused: the job is still there, or another program took it away.
      landing = gone ? { ids: next, focus: true, without: p.id } : { ids: [p.id, ...next], focus: true };
      onchanged();
      loadTrash();
      // The confirm promised the trash: say where it went and offer it back at once (UX-010).
      if (gone) deletedToast(gone, p.name);
    });

  /** Deleted jobs in the library's trash (removed attachments are left out), newest first. */
  let trash = $state<TrashEntry[]>([]);
  /** Why the trash could not be read: shown in its place, never as an empty trash (ERRUI-01). */
  let trashUnread = $state<unknown>(null);
  /** Only the newest trash listing is shown (audit 2026-11-24 ERR-1904). */
  const trashReads = sequence();
  async function loadTrash() {
    const k = trashReads.next();
    try {
      const entries = await api.listDeleted();
      if (!trashReads.current(k)) return;
      trash = entries.filter((e) => !e.file);
      trashUnread = null;
      // A delete notice whose entry left the trash offers nothing to restore (HUNT-1805).
      const left = new Set(trash.map((e) => e.entry));
      for (const entry of [...deleteToasts.keys()]) if (!left.has(entry)) dropDeleteToast(entry);
    } catch (e) {
      if (!trashReads.current(k)) return;
      // A link or a file in place of the trash is named by the library's own note (`foreign`).
      if (toAppError(e).code === "foreign_entry") trash = [];
      else trashUnread = e;
    }
  }
  // Again whenever the library changes (an AI client may delete or restore too).
  $effect(() => {
    void projects;
    loadTrash();
  });

  /** The delete toast offering each trash entry back, so a restore from the
   *  trash list takes the offer away (UI-001). */
  const deleteToasts = new Map<string, number>();
  function dropDeleteToast(entry: string) {
    const toast = deleteToasts.get(entry);
    if (toast !== undefined) dismiss(toast);
    deleteToasts.delete(entry);
  }
  function deletedToast(gone: TrashEntry, name: string) {
    deleteToasts.set(gone.entry, notify({ kind: "info", title: t("home.deleted", { name: gone.name || name }), key: gone.entry, action: { label: t("home.restore"), run: () => restore(gone) } }));
  }
  // The review banner's Delete job left the editor for the library: the
  // same notice, with Restore, and the focus on the list (UX-1703, UI-1702).
  const handed = takeDeleted();
  if (handed) deletedToast(handed.gone, handed.name);

  /** Brings a deleted job back into the library and selects it. Once: a
   *  double click must not restore and then report the entry missing (UI-001). */
  const restore = (e: TrashEntry) =>
    once(`trash:${e.entry}`, async () => {
      acted = document.activeElement;
      const inTrash = view.filter === "trash";
      const next = neighbours(trash.map((x) => x.entry), e.entry);
      let id: string | undefined;
      try {
        id = await api.restoreDeleted(e.entry);
      } catch (err) {
        // The entry left the trash meanwhile (an AI or another window
        // restored or removed it): say that, not "the job is no longer in
        // the folder" (HUNT-1805).
        if (toAppError(err).code === "not_found") {
          dropDeleteToast(e.entry);
          notify({ kind: "info", title: t("home.restoreGone", { name: e.name }) });
          onchanged();
        } else notifyError(err, "restore");
      }
      if (!id) return loadTrash();
      dropDeleteToast(e.entry);
      trash = trash.filter((x) => x.entry !== e.entry);
      notify({ kind: "info", title: t("home.restored", { name: e.name }) });
      landing = { ids: [id], select: true, focus: !inTrash };
      if (inTrash) void focusTrash(next);
      onchanged();
      loadTrash();
    });

  /** The focus on the first of these trash entries that is left, else on the Trash filter (HOME-15). */
  async function focusTrash(entries: string[]) {
    await tick();
    if (!focusLost(acted)) return;
    const buttons = [...(mainEl?.querySelectorAll<HTMLElement>("[data-entry]") ?? [])];
    const at = entries.map((x) => buttons.find((b) => b.dataset.entry === x)).find((b) => b);
    (at ?? trashEl)?.focus();
  }

  // First start: the example jobs were seeded with the core's built-in
  // names; give them the names of the UI language (UX-012). Once per app run.
  $effect(() => {
    const names = Object.fromEntries(examples.map((ex) => [ex.id, t(`ex.${ex.id}.name`)]));
    if (!examples.length) return;
    api
      .nameSeededExamples(names)
      .then((n) => n > 0 && onchanged())
      .catch((e) => notifyError(e, "list"));
    return;
  });

  const duplicate = (p: ProjectSummary) =>
    once(p.id, async () => {
      const from = document.activeElement;
      const id = await run("duplicate", () => api.duplicateProject(p.id, t("lib.copyName", { name: p.name })));
      if (id) {
        acted = from;
        // A tile keeps the focus on its menu button.
        landing = { ids: [id], select: true, focus: prefs.libraryView === "list" };
      } else void giveBack(from);
      await onchanged();
    });

  function setView(v: "list" | "grid") {
    prefs.libraryView = v;
    savePrefs();
  }

  /** The live pill's text: what an AI does now, else "Connect AI". */
  const pillText = () => (isFresh() && live.status ? `${actorName(live.status.actor)}: ${liveText(live.status)}` : t("ai.connect"));

  /** A fresh notice of an AI's bug report opens the report list; anything else, Connect AI. */
  function onpill() {
    if (isFresh() && live.status?.kind === "bug_report") {
      void openReportList();
      return;
    }
    onconnect();
  }

  /** Try again under "cannot be read": the jobs and the trash; one read at a time. */
  let rereading = $state(false);
  const reread = exclusive(
    async () => {
      await Promise.all([onchanged(), loadTrash()]);
    },
    (b) => (rereading = b),
  );

  /** A filter's count; none while the folder cannot be read. */
  const count = (n: number) => (unread ? "–" : n);

  const FILTERS: { id: Filter; icon: string }[] = [
    { id: "all", icon: "folder" },
    { id: "draft", icon: "draw" },
    { id: "offer", icon: "briefcase" },
    { id: "ordered", icon: "check" },
    { id: "done", icon: "roof" },
  ];
</script>

<svelte:window onfocus={onwindowfocus} />

<!-- In place of the list for as long as it cannot be read (HOME-07, ERRUI-01). -->
{#snippet unreadable(title: string, error: unknown)}
  {@const d = describeError(error, "list")}
  <div class="broken unread" role="alert" data-testid="library-unreadable">
    <i class="dot"></i>
    <div class="broken-text">
      <strong>{title}</strong>
      {#if dir}<code>{dir}</code>{/if}
      <small>{d.code}{#if d.detail}: {d.detail}{/if}</small>
    </div>
    <button class="btn sm" aria-disabled={rereading} onclick={reread}>{t("err.retry")}</button>
  </div>
{/snippet}

<div class="page">
  <header>
    <div class="brand"><Logo size={30} /><span>Tectora</span></div>
    <label class="search">
      <Icon name="search" size={16} />
      <input type="search" placeholder={t("lib.search")} bind:value={view.query} bind:this={searchEl} />
    </label>
    <div class="actions">
      <!-- The whole notice in its title (it is cut at 320 px); an AI's bug report opens the report list, where it waits (UI-2203). -->
      <button class="ai-btn" class:active={isFresh()} onclick={onpill} title={pillText()}>
        <span class="dot"></span>
        {pillText()}
      </button>
      <ReportButton />
      <LanguagePicker />
      <button class="icon-btn" onclick={onsettings} title={t("settings.button")} aria-label={t("settings.button")}><Icon name="gear" size={18} /></button>
      <button class="btn import" onclick={importJob} title={t("home.importJobHint")}><Icon name="upload" size={16} /><span class="label">{t("home.importJob")}</span></button>
      <button class="btn primary" onclick={() => (newJob = { example: null })}><Icon name="plus" size={16} />{t("lib.new")}</button>
    </div>
  </header>

  <div class="layout">
    <nav use:hscroll>
      <h3 class="nav-title">{t("lib.title")}</h3>
      {#each FILTERS as f}
        <button class:on={view.filter === f.id} aria-pressed={view.filter === f.id} onclick={() => (view.filter = f.id)}>
          <Icon name={f.icon} size={16} />{f.id === "all" ? t("lib.all") : t(`status.${f.id}`)}<span>{count(counts[f.id] ?? 0)}</span>
        </button>
      {/each}
      <button class:on={view.filter === "ai"} aria-pressed={view.filter === "ai"} onclick={() => (view.filter = "ai")}>
        <Icon name="sparkle" size={16} />{t("lib.byAi")}<span>{count(counts.ai)}</span>
      </button>
      <button class:on={view.filter === "review"} aria-pressed={view.filter === "review"} onclick={() => (view.filter = "review")} data-testid="lib-review">
        <Icon name="eye" size={16} />{t("lib.waitsReview")}<span>{count(counts.review)}</span>
      </button>
      {#if years.length > 1}
        <label class="year">
          <span>{t("lib.year")}</span>
          <select bind:value={view.year}>
            <option value={null}>{t("lib.anyYear")}</option>
            {#each years as y}<option value={y}>{y}</option>{/each}
          </select>
        </label>
      {/if}
      <hr />
      <button class:on={view.filter === "examples"} aria-pressed={view.filter === "examples"} onclick={() => (view.filter = "examples")}>
        <Icon name="house" size={16} />{t("home.examples")}<span>{examples.length}</span>
      </button>
      <button class:on={view.filter === "trash"} aria-pressed={view.filter === "trash"} onclick={() => (view.filter = "trash")} title={t("home.trashHint")} data-testid="lib-trash" bind:this={trashEl}>
        <Icon name="trash" size={16} />{t("home.trash")}<span>{unread || trashUnread ? "–" : trash.length}</span>
      </button>
      <button class="folder" title={dir} onclick={onsettings}><Icon name="folder" size={13} /><span>{`\u200E${dir}\u200E`}</span></button>
    </nav>

    <main bind:this={mainEl} onscroll={() => mainEl && (view.scroll = mainEl.scrollTop)}>
      <UpdateBanner />
      {#if view.filter === "trash"}
        <div class="head"><h2>{t("home.trash")} {#if !unread && !trashUnread}<span class="count">{trash.length}</span>{/if}</h2><p class="muted">{t("home.trashHint")}</p></div>
        {#if unread || trashUnread}
          {@render unreadable(unread ? t("lib.unreadable") : t("lib.trashUnreadable"), unread ?? trashUnread)}
        {:else if trash.length === 0}
          <div class="empty"><p>{t("home.trashEmpty")}</p></div>
        {:else}
          <ul class="trash" data-testid="trash-list">
            {#each trash as e (e.entry)}
              <li>
                <div class="trash-text"><strong title={e.name || e.id}>{e.name || e.id}</strong><small class="muted">{t("home.deletedWhen", { when: relativeTime(e.ts_ms) })}{#if isAi(e.actor)} · {actorName(e.actor)}{/if}</small></div>
                <button class="btn sm" data-entry={e.entry} disabled={busy.has(`trash:${e.entry}`)} onclick={() => restore(e)}><Icon name="undo" size={15} />{t("home.restore")}</button>
              </li>
            {/each}
          </ul>
        {/if}
      {:else if view.filter === "examples"}
        <div class="head"><h2>{t("home.examples")}</h2><p class="muted">{t("home.examplesHint")}</p></div>
        <div class="examples">
          {#each examples as ex (ex.id)}
            <button class="example" onclick={() => (newJob = { example: ex.id })}>
              <div class="ex-thumb"><PlanThumb outlines={ex.outlines} lines={ex.lines} padding={0.12} /></div>
              <div class="ex-text"><strong>{t(`ex.${ex.id}.name`)}</strong><span class="muted">{t(`ex.${ex.id}.desc`)}</span></div>
            </button>
          {/each}
        </div>
      {:else}
        <div class="head">
          <h2>{view.filter === "all" ? t("lib.all") : view.filter === "ai" ? t("lib.byAi") : view.filter === "review" ? t("lib.waitsReview") : t(`status.${view.filter}`)} {#if !unread}<span class="count">{rows.length}</span>{/if}</h2>
          <div class="seg">
            <button class:on={prefs.libraryView === "list"} aria-pressed={prefs.libraryView === "list"} onclick={() => setView("list")} aria-label={t("lib.list")} title={t("lib.list")}><Icon name="list" size={16} /></button>
            <button class:on={prefs.libraryView === "grid"} aria-pressed={prefs.libraryView === "grid"} onclick={() => setView("grid")} aria-label={t("lib.grid")} title={t("lib.grid")}><Icon name="grid" size={16} /></button>
          </div>
        </div>

        {#if broken.length && !unread}
          <div class="broken" role="alert">
            <i class="dot"></i>
            <div class="broken-text">
              <strong>{t("lib.broken", { n: broken.length })}</strong>
              <span>{t("lib.brokenHint")}</span>
              {#if showBroken}
                <ul>
                  {#each broken as b (b.id)}
                    <li><code>{b.id}.tectora</code> {describeBroken(b)}{#if b.detail}<small>{b.detail}</small>{/if}</li>
                  {/each}
                </ul>
              {/if}
            </div>
            <button class="btn sm" onclick={() => (showBroken = !showBroken)}>{showBroken ? t("err.hideDetails") : t("lib.brokenShow")}</button>
          </div>
        {/if}

        {#if foreign.length && !unread}
          <div class="broken" role="alert" data-testid="library-foreign">
            <i class="dot"></i>
            <div class="broken-text">
              <strong>{t("lib.foreign", { n: foreign.length })}</strong>
              {#each foreignSentences(foreign, jobName) as line (line)}<span data-testid="library-foreign-line">{line}</span>{/each}
              {#if showForeign}
                <ul>
                  {#each foreign as f (f.id)}
                    <li><code>{f.id}</code>{#if f.detail}<small>{f.detail}</small>{/if}</li>
                  {/each}
                </ul>
              {/if}
            </div>
            <button class="btn sm" onclick={() => (showForeign = !showForeign)}>{showForeign ? t("err.hideDetails") : t("lib.brokenShow")}</button>
          </div>
        {/if}

        {#if unread}
          {@render unreadable(t("lib.unreadable"), unread)}
        {:else if rows.length === 0}
          <div class="empty">
            {#if projects.length === 0}
              <Icon name="roof" size={36} />
              <p>{t("home.empty")}</p>
              <button class="btn primary" onclick={() => (newJob = { example: null })}><Icon name="plus" size={16} />{t("lib.new")}</button>
            {:else if view.query.trim()}
              <p>{t("home.noMatch", { q: shownQuery(view.query) })}</p>
            {:else if view.year !== null}
              <p>{t("home.noneInFilterYear", { filter: filterLabel, year: view.year })}</p>
            {:else}
              <p>{t("home.noneInFilter", { filter: filterLabel })}</p>
            {/if}
          </div>
        {:else if prefs.libraryView === "grid"}
          <div class="grid">
            {#each rows as p (p.id)}
              <ProjectCard project={p} onopen={() => openJob(p.id)} onduplicate={() => duplicate(p)} onreuse={() => (newJob = { example: null, from: p.id })} ondelete={() => remove(p)} />
            {/each}
          </div>
        {:else}
          <table>
            <thead>
              <tr>
                <th class="th-thumb"></th>
                {#each [["name", "lib.colName"], ["number", "job.number"], ["customer", "job.customer"]] as [k, label]}
                  <th class="c-{k}" aria-sort={ariaSort(k)}><button onclick={() => sortBy(k as SortKey)}>{t(label)}{#if view.sort.key === k}{view.sort.desc ? " ↓" : " ↑"}{/if}</button></th>
                {/each}
                <th class="c-status">{t("job.status")}</th>
                <th class="num" aria-sort={ariaSort("area")}><button onclick={() => sortBy("area")}>{t("lib.colArea")}{#if view.sort.key === "area"}{view.sort.desc ? " ↓" : " ↑"}{/if}</button></th>
                <th class="c-mod" aria-sort={ariaSort("modified")}><button onclick={() => sortBy("modified")}>{t("lib.colModified")}{#if view.sort.key === "modified"}{view.sort.desc ? " ↓" : " ↑"}{/if}</button></th>
              </tr>
            </thead>
            <tbody bind:this={tbody}>
              {#each rows as p (p.id)}
                <tr
                  class:sel={view.selectedId === p.id}
                  data-id={p.id}
                  tabindex={focusId === p.id ? 0 : -1}
                  onmousedown={(e) => e.button === 0 && rowPress.press(p.id, e.detail)}
                  onclick={() => pick(p.id)}
                  ondblclick={() => openJob(rowPress.target(p.id))}
                  onkeydown={(e) => onrowkey(e, p)}
                >
                  <td class="th-thumb"><div class="mini"><PlanThumb outlines={p.outlines} lines={p.lines} /></div></td>
                  <!-- Long texts are cut on screen only, the whole text in the title (owner decision 5 of audit r24, HUNT-2303). -->
                  <td class="c-name"><strong class="cut2" title={p.name}>{p.name}</strong>{#if p.job.address}<small class="cut" title={p.job.address}>{p.job.address}</small>{/if}</td>
                  <td class="c-number"><span class="cut" title={p.job.number || undefined}>{p.job.number || "—"}</span></td>
                  <td class="c-customer"><span class="cut" title={p.job.customer || undefined}>{p.job.customer || "—"}</span></td>
                  <td class="c-status"><span class="chip {p.job.status}">{t(`status.${p.job.status}`)}</span></td>
                  {#if storedArea(p) !== null}
                    <!-- An offer lists the area it was offered with; the current one is in the tooltip (UX-008). -->
                    <td class="num" title={storedAreaHint(cardArea(p))} data-testid="offer-area">{m2(storedArea(p) ?? 0)}{#if offerDiffers(p)}<small class="differs" title={t("lib.differsHint")}><i></i>{t("lib.differs")}</small>{/if}</td>
                  {:else}
                    <td class="num" title={cardAreaNote(p)} data-roof={cardRoof(p)}>{#if cardRoof(p) === "none" || cardRoof(p) === "partial"}<i class="roof-mark" role="img" aria-label={cardAreaNote(p)}></i>{/if}{cardArea(p)}</td>
                  {/if}
                  <td class="mod c-mod">
                    {relativeTime(p.modified_ms)}
                    {#if p.changed_by_ai}
                      <span class="ai-tag" data-testid="ai-tag" title={entryText(p.changed_by_ai)}><Icon name="sparkle" size={11} />{actorName(p.changed_by_ai.actor)}</span>
                    {/if}
                    {#if p.review_pending}
                      <span class="waits" data-testid="review-mark" title={t("lib.waitsReviewHint", { n: p.review_pending })}><i></i>{t("lib.waitsReview")}</span>
                    {:else if p.review_unread}
                      <span class="waits" data-testid="review-mark" title={t("lib.reviewUnreadHint")}><i></i>{t("lib.reviewUnread")}</span>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {/if}
    </main>

    {#if !unread && view.filter !== "examples" && view.filter !== "trash" && prefs.libraryView === "list" && !selected && rows.length}
      <!-- Half-screen: the detail strip keeps its place while nothing is
           selected, so a click that selects a row never moves the rows (the
           second press of a double-click lands on the same row). -->
      <div class="detail none">
        <div class="big"></div>
        <p class="muted">{t("lib.selectHint")}</p>
      </div>
    {:else if !unread && selected && view.filter !== "examples" && view.filter !== "trash" && prefs.libraryView === "list"}
      <aside class="detail">
        <div class="big"><PlanThumb outlines={selected.outlines} lines={selected.lines} /></div>
        <h3 title={selected.name}>{selected.name}</h3>
        <span class="chip {selected.job.status}">{t(`status.${selected.job.status}`)}</span>
        <dl>
          <dt>{t("job.number")}</dt><dd class="clamp" title={selected.job.number || undefined}>{selected.job.number || "—"}</dd>
          <dt>{t("job.customer")}</dt><dd class="clamp" title={selected.job.customer || undefined}>{selected.job.customer || "—"}</dd>
          <dt>{t("job.address")}</dt><dd class="clamp" title={selected.job.address || undefined}>{selected.job.address || "—"}</dd>
          <dt>{t("res.area")}</dt><dd title={cardAreaNote(selected)} data-roof={cardRoof(selected)}>{#if cardRoof(selected) === "none" || cardRoof(selected) === "partial"}<i class="roof-mark" role="img" aria-label={cardAreaNote(selected)}></i>{/if}{cardArea(selected)}</dd>
          <dt>{t("edge.pitch")}</dt><dd>{pitchText(selected.pitch_range)}</dd>
          {#if selected.dormers}<dt>{t("lib.dormers")}</dt><dd>{selected.dormers}</dd>{/if}
          <dt>{t("lib.files")}</dt><dd>{selected.files}</dd>
          {#if storedArea(selected) !== null}
            <dt>{t("lib.storedArea")}</dt><dd data-testid="detail-offer-area">{m2(storedArea(selected) ?? 0)}</dd>
          {/if}
          {#if selected.has_result}<dt>{t("lib.stored")}</dt><dd>{#if offerDiffers(selected)}<span class="differs" title={t("lib.differsHint")} data-testid="detail-differs"><i></i>{t("lib.differs")}</span>{:else}{t("lib.storedYes")}{/if}</dd>{/if}
          <dt>{t("lib.colModified")}</dt><dd>{relativeTime(selected.modified_ms)}</dd>
          {#if selected.review_pending}<dt>{t("lib.review")}</dt><dd><span class="waits" data-testid="detail-review-mark" title={t("lib.waitsReviewHint", { n: selected.review_pending })}><i></i>{t("lib.waitsReview")}</span></dd>{:else if selected.review_unread}<dt>{t("lib.review")}</dt><dd><span class="waits" data-testid="detail-review-mark" title={t("lib.reviewUnreadHint")}><i></i>{t("lib.reviewUnread")}</span></dd>{/if}
        </dl>
        {#if selected.notes}<p class="notes">{selected.notes}</p>{/if}
        {#if selected.last_activity}
          <div class="last" class:ai={isAi(selected.last_activity.actor)} data-testid="detail-last">
            <span>{actorLabel(selected.last_activity.actor)} · {relativeTime(selected.last_activity.ts_ms)}</span>
            {entryText(selected.last_activity)}
          </div>
        {/if}
        <div class="detail-actions">
          <button class="btn primary" onclick={() => openJob(selected!.id)}><Icon name="open" size={16} />{t("card.open")}</button>
          <button class="btn" disabled={busy.has(selected!.id)} onclick={() => duplicate(selected!)} title={t("card.duplicate")}><Icon name="copy" size={16} /><span class="label">{t("card.duplicate")}</span></button>
          <button class="btn reuse" onclick={() => (newJob = { example: null, from: selected!.id })} title={t("card.reuse")}><Icon name="plus" size={16} /><span class="label">{t("card.reuse")}</span></button>
          <button class="btn ghost danger" disabled={busy.has(selected!.id)} onclick={() => remove(selected!)} title={t("card.delete")}><Icon name="trash" size={16} /><span class="label">{t("card.delete")}</span></button>
        </div>
      </aside>
    {/if}
  </div>
</div>

{#if newJob}
  <NewJob
    {examples}
    {projects}
    initialExample={newJob.example}
    initialSource={newJob.from ?? null}
    onclose={() => (newJob = null)}
    oncreated={(id) => {
      newJob = null;
      openJob(id);
    }}
  />
{/if}

<style>
  .page {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 12px 20px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    font-size: 17px;
    letter-spacing: -0.01em;
  }
  .search {
    flex: 1;
    max-width: 420px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    height: var(--control-h);
    border-radius: 9px;
    background: var(--surface-2);
    color: var(--text-3);
  }
  .search input {
    flex: 1;
    border: none;
    background: transparent;
    height: 100%;
    padding: 0;
    box-shadow: none;
  }
  /* The field has no border of its own: the ring goes on the search box (UI-004). */
  .search:focus-within {
    box-shadow: 0 0 0 2px var(--focus);
  }
  .actions {
    margin-left: auto;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  /* The settings gear as tall as the buttons beside it (review UI-003). */
  .actions > .icon-btn {
    width: var(--control-h);
    height: var(--control-h);
  }
  .ai-btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 320px;
    height: var(--control-h);
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 99px;
    background: var(--surface);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ai-btn .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-3);
  }
  .ai-btn.active {
    background: var(--ai-soft);
    border-color: color-mix(in srgb, var(--ai) 50%, var(--border));
  }
  .ai-btn.active .dot {
    background: var(--ai);
  }
  .layout {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  nav {
    width: 220px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 16px 10px;
    background: var(--surface);
    border-right: 1px solid var(--border);
  }
  nav h3 {
    margin: 0 8px 8px;
    font-size: 12px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-3);
  }
  nav button {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border: none;
    border-radius: 8px;
    background: none;
    text-align: left;
    color: var(--text-2);
    font-weight: 500;
  }
  nav button span {
    margin-left: auto;
    font-size: 12px;
    color: var(--text-3);
  }
  nav button:hover {
    background: var(--surface-2);
  }
  nav button.on {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .year {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
    padding: 0 10px;
    font-size: 12px;
    color: var(--text-3);
  }
  .year select {
    flex: 1;
    min-width: 0;
    height: 30px;
  }
  nav hr {
    width: 100%;
    margin: 8px 0;
    border: none;
    border-top: 1px solid var(--border);
  }
  .folder {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: auto;
    padding: 4px 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    font-size: 11.5px;
    color: var(--text-3);
    text-align: left;
    min-width: 0;
  }
  .folder:hover {
    background: var(--surface-2);
    color: var(--text-2);
  }
  .folder span {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    direction: rtl;
    text-align: left;
  }
  main {
    flex: 1;
    min-width: 0;
    overflow: auto;
    padding: 0 24px 20px;
    container-type: inline-size;
    /* A row the focus moves to stays clear of the column headers. */
    scroll-padding-top: 38px;
  }
  /* The room above the content scrolls with it: as padding it would keep the
     column headers that far below the edge, with rows showing above them (HOME-17). */
  main::before {
    content: "";
    display: block;
    height: 20px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 14px;
  }
  .broken {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    margin-bottom: 14px;
    padding: 10px 12px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--surface);
    font-size: 13px;
  }
  /* An offer whose roof changed since: a small status mark, no tinted panel (UX-008). */
  .differs {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text);
    white-space: nowrap;
  }
  td .differs {
    display: flex;
    justify-content: flex-end;
    margin: 2px 0 0;
  }
  .differs i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 1px;
    background: var(--ai);
  }
  /* The library's trash: deleted jobs with Restore (UX-010). */
  .trash {
    display: grid;
    /* Not as wide as the longest name: Restore stays in view (HOME-01). */
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .trash li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .trash-text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }
  .trash-text strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .trash-text small {
    font-size: 12px;
  }
  .trash .btn.sm {
    height: 30px;
    padding: 0 10px;
    font-size: 13px;
    white-space: nowrap;
  }
  /* A roof the core refused, or refused for some buildings (ERRU-005). */
  .roof-mark {
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 6px;
    border-radius: 1px;
    vertical-align: middle;
    background: var(--danger);
  }
  .broken .dot {
    flex: none;
    width: 6px;
    height: 6px;
    margin-top: 6px;
    border-radius: 1px;
    background: var(--ai);
  }
  .broken-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .broken-text strong {
    font-weight: 600;
  }
  .broken-text > span {
    color: var(--text-2);
  }
  .broken ul {
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
    color: var(--text-2);
  }
  .broken li + li {
    margin-top: 6px;
  }
  .broken code,
  .broken small {
    font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    font-size: 11.5px;
  }
  .broken code {
    color: var(--text);
    margin-right: 6px;
  }
  .broken small {
    display: block;
    color: var(--text-3);
    word-break: break-word;
  }
  .head p {
    margin: 0;
    font-size: 13px;
  }
  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 650;
  }
  .count {
    margin-left: 6px;
    padding: 1px 8px;
    border-radius: 99px;
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 12px;
    font-weight: 600;
    vertical-align: middle;
  }
  .seg {
    display: flex;
    margin-left: auto;
    padding: 3px;
    border-radius: 9px;
    background: var(--surface-2);
  }
  .seg button {
    display: grid;
    place-items: center;
    width: 32px;
    height: 28px;
    border: none;
    border-radius: 7px;
    background: transparent;
    color: var(--text-2);
  }
  .seg button.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow);
  }
  table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    /* Not `hidden`: that makes the table the box its headers stick to, and they scrolled away (HOME-17). */
    overflow: clip;
    font-size: 13px;
  }
  th {
    position: sticky;
    top: 0;
    z-index: 1;
    padding: 0 10px;
    height: 36px;
    text-align: left;
    background: var(--surface-2);
    border-bottom: 1px solid var(--border);
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  th button {
    padding: 0;
    border: none;
    background: none;
    font: inherit;
    color: inherit;
  }
  td {
    padding: 8px 10px;
    border-bottom: 1px solid var(--border);
    vertical-align: middle;
  }
  tbody tr:last-child td {
    border-bottom: none;
  }
  tbody tr {
    cursor: default;
  }
  tbody tr:hover {
    background: color-mix(in srgb, var(--surface-2) 60%, transparent);
  }
  tbody tr.sel {
    background: var(--accent-soft);
  }
  tbody tr:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  td small {
    display: block;
    color: var(--text-3);
    font-size: 12px;
  }
  .th-thumb {
    width: 58px;
  }
  .mini {
    width: 42px;
    height: 34px;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
    /* "152,73 m²" on one line: the row keeps its height when the detail pane narrows the table (UI-008). */
    white-space: nowrap;
  }
  .mod {
    white-space: nowrap;
    color: var(--text-2);
  }
  /* The job's name keeps room for a word or two; the AI mark and the review
     mark go under the date instead of squeezing it (r22 UI-2103). */
  .c-name {
    min-width: 9em;
  }
  /* One line with an ellipsis (number, customer, address) or two (the
     name): one job with a 500-character number must not push the status,
     area and date of every job off the list (audit r24 HUNT-2303), also
     with the job card open beside the list at 1360x860 (audit r25
     UI-2403). The whole text is in the cell's title and the card. */
  .cut {
    display: block;
    max-width: 7em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .c-name .cut {
    max-width: 16em;
  }
  .cut2 {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    max-width: 16em;
    overflow: hidden;
  }
  .mod .ai-tag,
  .mod .waits {
    display: flex;
    width: fit-content;
    margin: 3px 0 0;
  }
  /* AI changes wait for the user's review (UX-2003): a status mark, not a panel. */
  .waits {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--ai-strong);
    white-space: nowrap;
  }
  .waits i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ai);
  }
  dd .waits {
    margin-left: 0;
  }
  .ai-tag {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    margin-left: 6px;
    padding: 1px 6px;
    border-radius: 99px;
    background: var(--ai-soft);
    color: var(--ai-strong);
    font-size: 11px;
    font-weight: 600;
  }
  .chip {
    display: inline-block;
    padding: 2px 8px;
    border-radius: 99px;
    font-size: 11.5px;
    font-weight: 600;
    white-space: nowrap;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .chip.offer {
    background: var(--status-offer-bg);
    color: var(--status-offer);
  }
  .chip.ordered {
    background: var(--status-ordered-bg);
    color: var(--status-ordered);
  }
  .chip.done {
    background: var(--status-done-bg);
    color: var(--status-done);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 18px;
  }
  .examples {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 12px;
  }
  .example {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px;
    text-align: left;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .example:hover {
    border-color: var(--accent);
    box-shadow: var(--shadow);
  }
  .ex-thumb {
    flex: none;
    width: 64px;
    height: 64px;
    padding: 6px;
    border-radius: 8px;
    background: var(--surface-2);
  }
  .ex-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .ex-text span {
    font-size: 12.5px;
  }
  .empty {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    place-items: center;
    gap: 10px;
    padding: 56px 20px;
    border: 1.5px dashed var(--border);
    border-radius: var(--radius);
    color: var(--text-3);
    text-align: center;
  }
  .empty p {
    margin: 0;
    max-width: min(420px, 100%);
    overflow-wrap: anywhere;
    color: var(--text-2);
  }
  .detail.none {
    display: none;
  }
  .detail {
    width: 300px;
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 18px;
    overflow: auto;
    background: var(--surface);
    border-left: 1px solid var(--border);
  }
  .big {
    width: 100%;
    height: 180px;
    padding: 14px;
    border-radius: 10px;
    background:
      linear-gradient(var(--plan-grid) 1px, transparent 1px) 0 0 / 16px 16px,
      linear-gradient(90deg, var(--plan-grid) 1px, transparent 1px) 0 0 / 16px 16px,
      var(--surface);
    border: 1px solid var(--border);
  }
  /* A very long name shows four lines at most, as the fields below it (audit r25 UI-2403). */
  .detail h3 {
    margin: 4px 0 0;
    font-size: 16px;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 12px;
    margin: 4px 0 0;
    width: 100%;
    font-size: 13px;
  }
  dt {
    color: var(--text-3);
  }
  dd {
    margin: 0;
  }
  /* A very long number, customer or address wraps anywhere and shows four lines at most (HUNT-2303). */
  dd.clamp {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .notes {
    margin: 0;
    font-size: 13px;
    color: var(--text-2);
    white-space: pre-wrap;
  }
  .last {
    width: 100%;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--surface-2);
    font-size: 12.5px;
  }
  .last.ai {
    background: var(--ai-soft);
  }
  .last span {
    display: block;
    font-weight: 600;
    color: var(--text-2);
  }
  .detail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    width: 100%;
  }
  /* A long label takes a second line instead of running out of the pane (HOME-22). */
  .detail-actions .btn {
    max-width: 100%;
    height: auto;
    min-height: var(--control-h);
    text-align: left;
  }
  .detail-actions .reuse {
    flex: 1 1 100%;
  }
  .danger {
    color: var(--danger);
  }

  /* ---- Responsive: half-screen and smaller windows ---- */
  td strong {
    overflow-wrap: anywhere;
  }
  /* Library columns give way as the list gets narrower (detail panel still shows them). */
  @container (max-width: 640px) {
    .c-number,
    .c-customer {
      display: none;
    }
  }
  @container (max-width: 470px) {
    .c-mod {
      display: none;
    }
  }
  @container (max-width: 360px) {
    .c-status {
      display: none;
    }
  }
  @media (max-width: 1180px) {
    header {
      gap: 14px;
    }
    .import .label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
    .import {
      position: relative;
      width: 34px;
      padding: 0;
      justify-content: center;
    }
    .ai-btn {
      max-width: 220px;
    }
    .detail {
      width: 260px;
    }
    .big {
      height: 150px;
    }
  }
  /* Half-screen: search on its own row, filters as a strip above the list. */
  @media (max-width: 960px) {
    header {
      flex-wrap: wrap;
      row-gap: 10px;
      padding: 10px 14px;
    }
    .search {
      order: 3;
      flex-basis: 100%;
      max-width: none;
    }
    .layout {
      flex-direction: column;
    }
    nav {
      width: auto;
      flex-direction: row;
      align-items: center;
      gap: 4px;
      flex-wrap: wrap;
      padding: 8px 10px;
      border-right: none;
      border-bottom: 1px solid var(--border);
    }
    nav .nav-title,
    nav .folder {
      display: none;
    }
    .year {
      flex: none;
      margin: 0;
    }
    .year span {
      display: none;
    }
    nav button {
      flex: none;
      height: 30px;
      gap: 6px;
      padding: 0 10px;
      white-space: nowrap;
    }
    nav button span {
      margin-left: 2px;
    }
    nav hr {
      width: auto;
      height: 20px;
      margin: 0 4px;
      border-top: none;
      border-left: 1px solid var(--border);
    }
    main {
      padding: 0 14px 14px;
    }
    main::before {
      height: 14px;
    }
    /* Selected job: compact panel under the list. */
    .detail {
      width: auto;
      flex-direction: row;
      flex-wrap: nowrap;
      align-items: center;
      gap: 6px 12px;
      height: 72px;
      padding: 10px 14px;
      overflow: hidden;
      border-left: none;
      border-top: 1px solid var(--border);
    }
    .detail.none {
      display: flex;
    }
    .detail.none p {
      flex: 1;
      min-width: 0;
      margin: 0;
      font-size: 13px;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .detail h3 {
      flex: 1;
      min-width: 0;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .detail > .chip {
      flex: none;
    }
    .detail-actions .label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
    .detail-actions .btn:not(.primary) {
      position: relative;
      width: 34px;
      padding: 0;
      justify-content: center;
    }
    .big {
      width: 64px;
      height: 52px;
      padding: 6px;
      background: var(--surface-2);
      border: none;
    }
    .detail h3 {
      margin: 0;
    }
    .detail dl,
    .detail .notes,
    .detail .last {
      display: none;
    }
    .detail-actions {
      width: auto;
      margin-left: auto;
      flex-wrap: nowrap;
    }
    .detail-actions .reuse {
      flex: none;
    }
  }
  /* Half-screen and low: one scrolling filter row, no thumbnail in the detail strip. */
  @media (max-width: 960px) and (max-height: 600px) {
    nav {
      flex-wrap: nowrap;
      overflow-x: auto;
    }
    .big {
      display: none;
    }
    .detail {
      height: 50px;
      padding: 8px 14px;
    }
  }
  @media (max-width: 640px) {
    .brand span {
      display: none;
    }
  }
</style>
