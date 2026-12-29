// What the board shows, from `sluice overview --json` (sluice/overview@1):
// pure functions over the document, so the tests need no sluice running.

import type {
  Cost,
  FailedAfterMerge,
  Flaky,
  Followed,
  Forecast,
  LastResult,
  Latest,
  Mine,
  Outcome,
  Overview,
  OverviewBranch,
  OverviewCandidate,
  OverviewFailed,
  OverviewHost,
  OverviewSession,
  OverviewTask,
  Recent,
  Room,
  WatchedWorktree,
} from "../types";

/** Whether `v` is an overview document: one with branches. */
export function isOverview(v: unknown): v is Overview {
  return typeof v === "object" && v !== null && Array.isArray((v as Overview).branches);
}

/**
 * Whether `v` is the overview a watch ends on where the repository has no
 * sluice: no records, and no branch the host holds with its policy.
 */
export function notSetUp(v: unknown): boolean {
  return isOverview(v) && v.set_up === false;
}

/** What the pane says where `/sluice`'s watch, too, found no sluice in the repository. */
export const NOT_SET_UP_LINES = [
  "sluice isn't set up in this repository.",
  "Ask Claude to set sluice up in this repository.",
] as const;

/**
 * The message of the error document a failing overview prints
 * (`{"error":{"kind","message","next"}}`), on one line; null for anything else.
 */
export function errorMessage(v: unknown): string | null {
  const e = typeof v === "object" && v !== null ? (v as { error?: unknown }).error : undefined;
  const message =
    typeof e === "object" && e !== null ? (e as { message?: unknown }).message : undefined;
  if (typeof message !== "string") return null;
  return message.trim().replace(/\s*\n\s*/g, " ");
}

/** `sluice: <message>`, the band's one line for an error document; null for anything else. */
export function errorLine(v: unknown): string | null {
  const message = errorMessage(v);
  return message === null ? null : `sluice: ${message}`;
}

/**
 * Each host serving a remote on a line of its own, in the overview's order:
 * `host box · 8 of 12 cores and 12G of 48G held`, what its runs hold of its
 * allocation by its last sign of life in the host line's words; `host gone
 * · lapsed` for a host that has lapsed; and `host old` alone where its sign
 * of life gives no allocation. No host's room is summed with another's, since
 * a run fits on one host or waits, and no host's `room` is read.
 */
export function hostLines(hosts: readonly OverviewHost[]): string[] {
  return hosts.map((h) => {
    if (h.lapsed) return `host ${h.host} · lapsed`;
    if (h.allocation && h.holds) return `host ${h.host} · ${heldOf(h.holds, h.allocation)}`;
    return `host ${h.host}`;
  });
}

/** A failed test by name, and the system it failed on where there is one. */
export function failedName(f: OverviewFailed): string {
  return f.system ? `${f.task} (${f.system})` : f.task;
}

/** ` 19:42 on devbox`: when and where a run ran, each left out when the record lacks it. */
function ranAt(at: string | undefined, host: string | undefined): string {
  const time = at ? at.slice(11, 16) : "";
  return `${time ? ` ${time}` : ""}${host ? ` on ${host}` : ""}`;
}

/**
 * The headings of a flaky failure's two runs: this run's outcome, time and
 * host, then the run it contradicts, with its branch and combination too.
 */
export function flakyLines(f: Flaky): [string, string] {
  const word = (o: "pass" | "fail") => (o === "pass" ? "passed" : "failed");
  const o = f.other;
  return [
    `this run: ${word(f.here)}${ranAt(f.at, f.host)}`,
    `the run it contradicts: ${word(o.outcome)}${ranAt(o.at, o.host)} · ${o.branch} ${o.combination.slice(0, 7)}`,
  ];
}

/** `2m10s`, `45s`, `1h03m`. */
export function duration(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m${String(s % 60).padStart(2, "0")}s`;
  return `${Math.floor(s / 3600)}h${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}m`;
}

/** `15m` for a limit: whole minutes where it divides. */
export function limit(seconds: number): string {
  return seconds % 60 === 0 && seconds < 3600 ? `${seconds / 60}m` : duration(seconds);
}

export function ids(list: readonly number[]): string {
  return list.map((i) => `#${i}`).join("+");
}

/** The combinations under test on a branch. */
export function testing(b: OverviewBranch) {
  return b.candidates.filter((c) => c.state === "testing" || c.state === "starting");
}

/** Seconds since an RFC 3339 time, at `now` (ms since the epoch). */
export function since(at: string | undefined, now: number): number | undefined {
  if (!at) return undefined;
  const t = Date.parse(at);
  return Number.isNaN(t) ? undefined : (now - t) / 1000;
}

/** What a recent log line says, in a few words. */
export function recentWords(r: Recent): string {
  const short = (v: unknown) => (typeof v === "string" ? v.slice(0, 7) : "");
  switch (r.event) {
    case "landed":
      return `${(r.ids ?? []).map((i) => `#${i}`).join(" ")} landed as ${short(r.to)}`;
    case "blamed":
      return `#${r.id} blamed on ${short(r.combination)}`;
    case "conflict":
      return `#${r.id} conflict · ${r.paths.join(", ")}`;
  }
}

/** `main+#80+#81`: a combination as the band names it. */
export function combination(branch: string, list: readonly number[]): string {
  return [branch, ...list.map((i) => `#${i}`)].join("+");
}

/** The submissions in no combination under test. */
export function waiting(b: OverviewBranch): number[] {
  const under = new Set(testing(b).flatMap((c) => c.submissions));
  return b.submissions.map((s) => s.id).filter((i) => !under.has(i));
}

export function plural(n: number, word: string): string {
  return `${n} ${word}${n === 1 ? "" : "s"}`;
}

/** Whether a task has ended, however. */
export function ended(t: OverviewTask): boolean {
  return t.state === "passed" || t.state === "failed" || t.state === "replayed";
}

/** Ten cells, one filled for each tenth of the tasks ended, rounded down. */
export function bar(done: number, total: number): string {
  const full = total > 0 ? Math.floor((10 * Math.min(done, total)) / total) : 0;
  return "▓".repeat(full) + "░".repeat(10 - full);
}

/** `3/5 ▓▓▓▓▓▓░░░░`: how many of a run's tasks have ended, or null when its runner says nothing. */
export function progress(c: { tasks?: OverviewTask[] }): string | null {
  if (!c.tasks || c.tasks.length === 0) return null;
  const done = c.tasks.filter(ended).length;
  return `${done}/${c.tasks.length} ${bar(done, c.tasks.length)}`;
}

const MARK = { passed: "✓", replayed: "✓", failed: "✗", running: "…", waiting: "·" } as const;

/** What follows a task's name: how long it took once ended, how long it has run, else its state. */
function taskDetail(t: OverviewTask, now: number): string {
  if (t.state === "replayed") return "replayed";
  if (t.state === "running") {
    const took = since(t.started, now);
    return took === undefined ? "running" : `running ${duration(took)}`;
  }
  if (t.state === "waiting") return t.state;
  const took = t.started && t.ended ? (Date.parse(t.ended) - Date.parse(t.started)) / 1000 : NaN;
  return Number.isNaN(took) ? t.state : duration(took);
}

/**
 * The pane's task list: ended tasks in the order they ended, then running
 * ones, then waiting ones, names padded and times right-aligned, at `now`.
 */
export function taskLines(
  c: { tasks?: OverviewTask[] },
  now: number,
): { state: OverviewTask["state"]; text: string }[] {
  const tasks = c.tasks ?? [];
  const rank = (t: OverviewTask) => (ended(t) ? 0 : t.state === "running" ? 1 : 2);
  const order = tasks
    .map((t, i) => ({ t, i }))
    .sort(
      (a, b) =>
        rank(a.t) - rank(b.t) ||
        (ended(a.t) ? Date.parse(a.t.ended ?? "") - Date.parse(b.t.ended ?? "") || 0 : 0) ||
        a.i - b.i,
    )
    .map((x) => x.t);
  const name = Math.max(0, ...order.map((t) => t.target.length));
  const detail = Math.max(0, ...order.map((t) => taskDetail(t, now).length));
  return order.map((t) => ({
    state: t.state,
    text: `${MARK[t.state]} ${t.target.padEnd(name)}  ${taskDetail(t, now).padStart(detail)}`,
  }));
}

/** How many opened rows the pane keeps, the oldest let go first. */
const OPENED = 200;

/** The rows opened in place, with `key` opened, or folded when it was open. */
export function flipped(list: readonly string[], key: string): string[] {
  return list.includes(key) ? list.filter((k) => k !== key) : [...list, key].slice(-OPENED);
}

/** A place of a branch held because its release failed and tried no more (123). */
export type HeldPlace = {
  /** A checkout by its name, which every host's overview lists; a worktree or a preview by its host's. */
  key: string;
  branch: string;
  /** `sluice/try/main/48`, `worktree unit-a` or `preview docs`. */
  name: string;
  /** What `sluice release` is given to release it. */
  release: string;
  tries: number;
  /** The last line of what failed. */
  failed: string;
  /** Another host's, on which alone it is released. */
  host: string | null;
};

/** The last line of `text` with anything on it. */
function lastLine(text: string | undefined): string {
  const lines = (text ?? "").split("\n").map((l) => l.trim());
  return lines.filter((l) => l !== "").pop() ?? "";
}

/**
 * Every place the overview holds because its release failed and tried no
 * more: its branches' checkouts, then its worktrees and its previews. A
 * sluice older than them gives none.
 */
export function heldAll(doc: Overview): HeldPlace[] {
  const checkouts = doc.branches.flatMap((b) =>
    (b.held_checkouts ?? [])
      .filter((f) => f.stopped)
      .map((f) => ({
        key: `checkout ${f.place}`,
        branch: b.branch,
        name: f.place,
        release: f.place,
        tries: f.tries,
        failed: lastLine(f.failed),
        host: f.host && f.host !== doc.host ? f.host : null,
      })),
  );
  const worktrees = doc.sessions
    .filter((s) => s.release_failed?.stopped)
    .map((s) => ({
      key: `worktree ${doc.host} ${s.worktree}`,
      branch: s.branch,
      name: `worktree ${basename(s.worktree)}`,
      release: `--worktree ${s.worktree}`,
      tries: s.release_failed?.tries ?? 0,
      failed: lastLine(s.release_failed?.failed),
      host: null,
    }));
  const previews = doc.previews
    .filter((p) => p.release_failed?.stopped)
    .map((p) => ({
      key: `preview ${doc.host} ${p.name}`,
      branch: p.branch,
      name: `preview ${p.name}`,
      release: p.name,
      tries: p.release_failed?.tries ?? 0,
      failed: lastLine(p.release_failed?.failed),
      host: null,
    }));
  return [...checkouts, ...worktrees, ...previews];
}

/** A branch's held places. */
export function heldPlaces(doc: Overview, branch: string): HeldPlace[] {
  return heldAll(doc).filter((p) => p.branch === branch);
}

/** The branches of held places that the overview lists no records of. */
export function unlistedHeld(doc: Overview): string[] {
  const listed = new Set(doc.branches.map((b) => b.branch));
  return [...new Set(heldAll(doc).map((p) => p.branch))].filter((b) => !listed.has(b)).sort();
}

/** `2 held: release failed`, beside "held" alone, which the footer's worktrees take. */
export function heldWords(n: number): string {
  return `${n} held: release failed`;
}

/**
 * A held place's two rows under RELEASE FAILED, in the herdr popup's words:
 * what failed, then how to run its release again or free it without.
 */
export function heldLines(p: HeldPlace): [string, string] {
  const on = p.host ? ` on ${p.host}` : "";
  const times = p.tries === 1 ? "once" : `${p.tries} times`;
  const failed = p.failed ? ` · ${p.failed}` : "";
  return [
    `✗ ${p.name} held${on} · failed ${times}${failed}`,
    `${p.host ? `on ${p.host}: ` : ""}sluice release ${p.release} · --accept-failure frees it without`,
  ];
}

/** What failed after a merge into a branch and has not passed since; none from an older sluice. */
export function failedAfterMerge(b: OverviewBranch): FailedAfterMerge[] {
  return b.after_merge?.failed ?? [];
}

/**
 * Such a failure's two rows under FAILED AFTER A MERGE, in the herdr popup's
 * words: the check, its commit and what failed, then what shows its log.
 */
export function failedAfterMergeLines(branch: string, f: FailedAfterMerge): [string, string] {
  return [
    `✗ ${f.check} at ${f.revision.slice(0, 7)}${f.why ? ` · ${f.why}` : ""}`,
    `sluice status ${branch} has its log`,
  ];
}

/** Whether a branch has anything queued or under test; the rest are left out of the band. */
export function busy(b: OverviewBranch): boolean {
  return b.depth > 0 || testing(b).length > 0;
}

/**
 * Whether the pane shows a branch: one busy, or whose last event is under a
 * quarter of an hour old, so a host with many idle branches shows its queues
 * and a landing is still seen once its queue is empty; or one with `held`
 * places held because their release failed, or a check that failed after a
 * merge.
 */
export function shown(b: OverviewBranch, now: number, held = 0): boolean {
  const last = b.recent[b.recent.length - 1];
  const age = last ? since(last.at, now) : undefined;
  return busy(b) || held > 0 || failedAfterMerge(b).length > 0 || (age !== undefined && age < 900);
}

/**
 * `held back by 1 agent's checks`: what holds the queue back, when it is
 * `n` agents' checks. sluice decides it, and the overview gives each branch
 * it holds back `held_by_checks`; the board tests no room of its own.
 */
export function checksWords(n: number): string {
  return n === 1 ? "held back by 1 agent's checks" : `held back by ${n} agents' checks`;
}

/**
 * The band's line for one branch, or null when it has nothing to show; last,
 * how many of its places are `held` because their release failed.
 */
export function branchLine(b: OverviewBranch, now: number, held = 0): string | null {
  if (!busy(b) && held === 0) return null;
  const under = testing(b);
  const parts = [`sluice ${b.branch}`, plural(b.depth, "submission")];
  for (const c of under) {
    const took = since(c.started, now);
    const clock =
      took === undefined ? "" : ` ${duration(took)}${c.limit ? `/${limit(c.limit)}` : ""}`;
    const done = progress(c);
    parts.push(`testing ${combination(b.branch, c.submissions)}${done ? ` ${done}` : ""}${clock}`);
  }
  const idle = waiting(b);
  if (idle.length > 0) parts.push(`${idle.map((i) => `#${i}`).join(" ")} waiting`);
  const last = b.recent[b.recent.length - 1];
  if (last) parts.push(`last ${recentWords(last)}`);
  if (b.held_by_checks) parts.push(checksWords(b.held_by_checks));
  if (held > 0) parts.push(heldWords(held));
  return parts.join(" · ");
}

/** A branch the overview lists no records of, as one with nothing queued. */
function noRecords(branch: string): OverviewBranch {
  return {
    branch,
    at: null,
    version: 0,
    window: 0,
    parallel: null,
    depth: 0,
    candidates: [],
    submissions: [],
    recent: [],
  };
}

/** The branch named for this session first, then the rest in the overview's order. */
export function namedFirst<B extends { branch: string }>(
  branches: readonly B[],
  named: string | null,
): B[] {
  if (!named) return [...branches];
  return [
    ...branches.filter((b) => b.branch === named),
    ...branches.filter((b) => b.branch !== named),
  ];
}

/**
 * The band: one line per branch with a queue or a held place, in the
 * overview's order but for the branch named for this session, first, and
 * then the branches with no records that have a held place; empty when none
 * has.
 */
export function bandLines(
  doc: Overview | null,
  now: number,
  named: string | null = null,
): string[] {
  // A document an earlier load took without branches shows nothing.
  if (!isOverview(doc)) return [];
  return [...namedFirst(doc.branches, named), ...unlistedHeld(doc).map(noRecords)]
    .map((b) => branchLine(b, now, heldPlaces(doc, b.branch).length))
    .filter((l): l is string => l !== null);
}

/**
 * The state of a branch named for a session whose worktree can't say it, in
 * the herdr plugin's words for a pane's: `release · 3 queued · #12 testing
 * 3/8 · 2 checking`, its oldest combination under test and the agents'
 * checks held to it; `release · nothing queued`, or `release · no records`
 * when the overview does not list it.
 */
export function namedLine(doc: Overview, branch: string, now: number): string {
  const b = doc.branches.find((x) => x.branch === branch);
  if (!b) return `${branch} · no records`;
  const parts = [branch];
  const queued = waiting(b).length;
  if (queued > 0) parts.push(`${queued} queued`);
  const under = testing(b);
  const key = (c: OverviewCandidate) => c.started ?? "~";
  const oldest = under.reduce<OverviewCandidate | undefined>(
    (min, c) => (min === undefined || key(c) < key(min) ? c : min),
    undefined,
  );
  if (oldest) {
    const tasks = oldest.tasks ?? [];
    const took = since(oldest.started, now);
    const count =
      tasks.length > 0
        ? ` ${tasks.filter(ended).length}/${tasks.length}`
        : took === undefined
          ? ""
          : ` ${Math.floor(took / 60)}m`;
    const more = under.length > 1 ? ` +${under.length - 1} more` : "";
    parts.push(`${ids(oldest.submissions)} testing${count}${more}`);
  }
  const checking = doc.sessions.filter((s) => s.branch === branch && s.run).length;
  if (checking > 0) parts.push(`${checking} checking`);
  if (parts.length === 1) parts.push("nothing queued");
  return parts.join(" · ");
}

/** How long a finished check stays in the pane: as long as a recent event does. */
const CHECK_SHOWN = 900;

const OUTCOME_WORD: Record<LastResult["outcome"], string> = {
  pass: "passed",
  fail: "failed",
  timed_out: "timed out",
  lost: "lost",
  stopped: "stopped",
  not_run: "not run",
};

/**
 * What a finished check is worth: `14 passed · reused when submitted` when
 * the gate takes its passes, `· not kept: uncommitted changes` when the
 * checkout held more than its head, `2 of 14 failed` when any failed.
 */
export function finishedWords(r: LastResult): string {
  const tasks = r.tasks ?? [];
  const failed = tasks.filter((t) => t.state === "failed").length;
  if (failed > 0) return `${failed} of ${tasks.length} failed`;
  const passed = tasks.filter((t) => t.state === "passed" || t.state === "replayed").length;
  const words = tasks.length > 0 ? `${passed} passed` : OUTCOME_WORD[r.outcome];
  if (r.outcome !== "pass") return words;
  if (r.reused) return `${words} · reused when submitted`;
  if (r.kind === "checks" && !r.recorded) return `${words} · not kept: uncommitted changes`;
  return words;
}

/** A worktree's last path segment: the name an agent's checkout goes by. */
function basename(path: string): string {
  return (
    path
      .split("/")
      .filter((s) => s !== "")
      .pop() ?? path
  );
}

/** One row of CHECKING: an agent's check going, or one that ended this quarter hour. */
export type CheckRow = {
  key: string;
  state: "running" | "passed" | "failed" | "ended";
  text: string;
  /** The checkout it came from, whose run the row opens to. */
  session: OverviewSession;
};

function checkRow(s: OverviewSession, now: number): CheckRow | null {
  const who = `${basename(s.worktree)} → ${s.branch}`;
  if (s.run) {
    const took = since(s.run.started, now);
    const clock = took === undefined ? [] : [duration(took)];
    const what = s.run.command ?? progress(s.run);
    return {
      key: s.worktree,
      state: "running",
      text: [who, ...(what ? [what] : []), ...clock].join(" "),
      session: s,
    };
  }
  const r = s.last_result;
  const age = r ? since(r.at, now) : undefined;
  if (!r || age === undefined || age >= CHECK_SHOWN) return null;
  const words = finishedWords(r);
  return {
    key: s.worktree,
    state: r.outcome === "pass" ? "passed" : r.outcome === "fail" ? "failed" : "ended",
    text: `${who} ${words}`,
    session: s,
  };
}

/**
 * What a CHECKING row opens to: the tasks of the run going, else of the run
 * that ended; a command's run has none, and says what it runs while it goes,
 * since a finished run keeps no command.
 */
export function checkLines(
  s: OverviewSession,
  now: number,
): { state?: OverviewTask["state"]; text: string }[] {
  const run = s.run ?? s.last_result;
  if (s.run?.command) return [{ text: `runs ${s.run.command} · no tasks` }];
  if (!s.run && s.last_result?.kind === "command") return [{ text: "ran a command · no tasks" }];
  if (!run?.tasks || run.tasks.length === 0) return [{ text: "no tasks reported" }];
  return taskLines(run, now);
}

/** CHECKING: agents' checks, as load on the host and never as submissions. */
export function checkRows(doc: Overview, now: number): CheckRow[] {
  return doc.sessions.map((s) => checkRow(s, now)).filter((r): r is CheckRow => r !== null);
}

/** One row of PREVIEWS: its words, then each address the stack answers on, by label. */
export type PreviewRow = { name: string; words: string; addresses: [string, string][] };

/** PREVIEWS: `preview/4f1c2aa0e1b2  main@4f1c2aa  up`, and its addresses in the overview's order. */
export function previewRows(doc: Overview): PreviewRow[] {
  return doc.previews.map((p) => ({
    name: p.name,
    words: `${p.name}  ${p.branch}@${p.revision.slice(0, 7)}  ${p.state}`,
    addresses: Object.entries(p.addresses ?? {}),
  }));
}

/**
 * A size in bytes as `sluice status` words memory: `12G`, `1.5G`, `512M`,
 * to a tenth of its unit, and bytes below a kibibyte as `0B`.
 */
export function size(bytes: number): string {
  for (const [unit, name] of [
    [2 ** 30, "G"],
    [2 ** 20, "M"],
    [2 ** 10, "K"],
  ] as const) {
    if (bytes >= unit) return `${Math.round((bytes / unit) * 10) / 10}${name}`;
  }
  return `${bytes}B`;
}

/**
 * `8 of 12 cores and 12G of 48G held`: what `holds` holds of `allocation`;
 * or `8 of 12 cores held, memory not declared` where it holds no memory, as
 * `sluice status` words it. A run holds memory only where a check of it
 * declares some, so the memory is never said to be free.
 */
export function heldOf(holds: Cost, allocation: Cost): string {
  if (holds.memory === 0) {
    return `${holds.cores} of ${allocation.cores} cores held, memory not declared`;
  }
  return `${holds.cores} of ${allocation.cores} cores and ${size(holds.memory)} of ${size(allocation.memory)} held`;
}

/**
 * The host line as `sluice status` gives it: `host: 9 of 12 cores and 12G
 * of 48G held · 3 queue · 1 agent · waiting: 1 agent · an agent's next`,
 * each count left out while none; null while no run holds room or waits,
 * and from a sluice whose room gives no cores and memory.
 */
export function hostLine(room: Room | undefined): string | null {
  if (!room?.cores || !room.memory) return null;
  const waiting = room.waiting ?? { queue: 0, sessions: 0 };
  if (room.queue + room.sessions + waiting.queue + waiting.sessions === 0) return null;
  const { cores, memory } = room;
  const holds = { cores: cores.queue + cores.sessions, memory: memory.queue + memory.sessions };
  const allocation = { cores: cores.allocation, memory: memory.allocation };
  const parts = [`host: ${heldOf(holds, allocation)}`];
  if (room.queue > 0) parts.push(`${room.queue} queue`);
  if (room.sessions > 0) parts.push(plural(room.sessions, "agent"));
  if (waiting.queue + waiting.sessions > 0) {
    const waits: string[] = [];
    if (waiting.queue > 0) waits.push(plural(waiting.queue, "combination"));
    if (waiting.sessions > 0) waits.push(plural(waiting.sessions, "agent"));
    parts.push(`waiting: ${waits.join(", ")}`);
    if (room.turn === "sessions") parts.push("an agent's next");
  }
  return parts.join(" · ");
}

/** Whether times on the board move: a combination under test, or a check going or just ended. */
export function moving(doc: Overview | null, now: number): boolean {
  if (!doc) return false;
  return doc.branches.some((b) => testing(b).length > 0) || checkRows(doc, now).length > 0;
}

/** Whether a submission is this session's; a session state with no ids holds none. */
export function isMine(
  s: { id: number; from: { worktree: string; path?: string } },
  mine: Mine,
): boolean {
  return (
    (mine.root !== null && s.from.path === mine.root) ||
    (mine.ids ?? []).includes(s.id) ||
    mine.pulls.includes(s.from.worktree)
  );
}

/** `mine` with every active submission of the document that is this session's. */
export function learn(doc: Overview, mine: Mine): Mine {
  const found = doc.branches
    .flatMap((b) => b.submissions)
    .filter((s) => isMine(s, mine))
    .map((s) => s.id);
  const own = mine.ids ?? [];
  const more = found.filter((i) => !own.includes(i));
  return more.length === 0 ? mine : { ...mine, ids: [...own, ...more] };
}

/** A recent line's identity, so two overviews are compared line by line. */
export function key(branch: string, r: Recent): string {
  return `${branch}:${r.event}:${r.id ?? (r.ids ?? []).join(",")}:${r.at}`;
}

/**
 * The outcomes of this session's submissions that `next` shows and `prev`
 * did not: a landing, a blame or a conflict naming one of `mine.ids`.
 */
export function outcomes(prev: Overview, next: Overview, mine: Mine): Outcome[] {
  const out: Outcome[] = [];
  const own = mine.ids ?? [];
  const before = new Set(prev.branches.flatMap((b) => b.recent.map((r) => key(b.branch, r))));
  for (const b of next.branches) {
    for (const r of b.recent) {
      if (before.has(key(b.branch, r))) continue;
      if (r.event === "landed") {
        for (const id of r.ids ?? []) {
          if (own.includes(id)) {
            out.push({ branch: b.branch, id, word: "landed", to: String(r.to ?? "") });
          }
        }
      } else if ((r.event === "blamed" || r.event === "conflict") && r.id !== undefined) {
        if (own.includes(r.id)) {
          out.push({
            branch: b.branch,
            id: r.id,
            word: r.event === "blamed" ? "failed" : "conflict",
            combination: typeof r.combination === "string" ? r.combination : undefined,
            paths: r.paths,
          });
        }
      }
    }
  }
  return out;
}

/** What `sluice submit` printed that names this session's work. */
export function submitted(stdout: string): { ids: number[]; pulls: string[] } {
  const ids = [
    ...stdout.matchAll(/submission (\d+) to /g),
    ...stdout.matchAll(/"id":\s*(\d+)/g),
  ].map((m) => Number(m[1]));
  const pulls = [
    ...stdout.matchAll(/(?:opened|updated) #(\d+)/g),
    ...stdout.matchAll(/"pull_request":\s*(\d+)/g),
  ].map((m) => `pull/${m[1]}`);
  return { ids, pulls };
}

/**
 * The status line: what is queued, and where this session's work stands;
 * with no submission of its own, the state of the branch named for it. It
 * ends with how many places are held because their release failed, and
 * shows them with nothing queued.
 */
export function statusLine(
  doc: Overview | null,
  mine: Mine,
  named: string | null = null,
  now = 0,
): string | undefined {
  if (!doc) return undefined;
  const queued = doc.branches.reduce((n, b) => n + b.depth, 0);
  const own = doc.branches.flatMap((b) => b.submissions).filter((s) => isMine(s, mine));
  const by = doc.branches.find((b) => b.held_by_checks)?.held_by_checks;
  const checks = by ? ` · ${checksWords(by)}` : "";
  const count = heldAll(doc).length;
  const held = count > 0 ? ` · ${heldWords(count)}` : "";
  if (named && own.length === 0) return `sluice: ${namedLine(doc, named, now)}${checks}${held}`;
  if (queued === 0 && own.length === 0)
    return count > 0 ? `sluice: ${heldWords(count)}` : undefined;
  const yours = own.map((s) => ` · yours #${s.id} ${s.state}`).join("");
  return `sluice: ${plural(queued, "submission")}${yours}${checks}${held}`;
}

/** What a `sluice inbox` run gave: its exit and output, or null when it did not run. */
export type Collected = { exitCode: number; stdout: string; stderr: string } | null;

/**
 * What the board does with a `sluice inbox` run: the turn's text,
 * sluice's words as printed, or null when it printed nothing; and the toast,
 * when sluice could not read a branch or the collect failed.
 */
export function collectedWords(got: Collected): { text: string | null; toast: string | null } {
  const said = got?.stderr
    .split("\n")
    .map((l) => l.trim())
    .find((l) => l !== "" && !l.includes("holds an earlier sluice's record"));
  if (got && (got.exitCode === 0 || got.exitCode === 3)) {
    const lines = got.stdout.split("\n");
    while (lines.length > 0 && lines.at(-1)!.trim() === "") lines.pop();
    const text = lines.join("\n");
    return { text: text === "" ? null : text, toast: got.exitCode === 3 ? (said ?? null) : null };
  }
  const why = said ?? (got ? `it exited ${got.exitCode}` : "it could not be run");
  return { text: null, toast: `sluice: couldn't collect this session's outcomes: ${why}` };
}

/**
 * The session's latest submission the document shows: still in a queue, or
 * named by a recent landing, blame or conflict. Null when it shows none.
 */
export function latest(doc: Overview, mine: Mine): Latest | null {
  let found: Latest | null = null;
  const see = (l: Latest) => {
    if (!found || l.id > found.id) found = l;
  };
  const own = mine.ids ?? [];
  for (const b of doc.branches) {
    for (const s of b.submissions)
      if (isMine(s, mine)) see({ id: s.id, branch: b.branch, conflict: false, active: true });
    for (const r of b.recent) {
      const named = r.id !== undefined ? [r.id] : (r.ids ?? []);
      for (const id of named)
        if (own.includes(id) && !b.submissions.some((s) => s.id === id))
          see({ id, branch: b.branch, conflict: r.event === "conflict", active: false });
    }
  }
  return found;
}

/**
 * The branch the session's work would land on: its latest submission's,
 * else the one its checkout's runs are held to, else the only branch.
 */
export function forecastBranch(doc: Overview, mine: Mine): OverviewBranch | null {
  const name =
    latest(doc, mine)?.branch ??
    doc.sessions.find((s) => mine.root !== null && s.worktree === mine.root)?.branch ??
    (doc.branches.length === 1 ? doc.branches[0]!.branch : undefined);
  return doc.branches.find((b) => b.branch === name) ?? null;
}

/**
 * Whether to forecast the session's work on `b`: not while a submission of
 * its own waits there or is under test, which the round judges itself.
 */
export function forecasts(b: OverviewBranch, mine: Mine): boolean {
  return b.at !== null && !b.submissions.some((s) => isMine(s, mine));
}

/**
 * What a forecast rests on: the head and how many of its commits aren't on
 * the branch, as the worktree's line says them, the branch's revision, and
 * the others waiting.
 */
export function forecastKey(head: string, ahead: number, b: OverviewBranch, mine: Mine): string {
  const others = b.submissions
    .filter((s) => !isMine(s, mine))
    .map((s) => s.id)
    .sort((x, y) => x - y);
  return `${head} ${ahead} ${b.at ?? ""} ${others.join(",")}`;
}

/**
 * How many commits of the worktree's head aren't on `branch`, as its line
 * says; none where the line counts none against it.
 */
export function aheadOf(t: Followed, branch: string): number {
  return t.ahead[branch] ?? 0;
}

/**
 * What the board's watch, `sluice overview --json --watch --stdin`, is given
 * on its input: the session's folder to serve, and its worktree to follow.
 */
export function watchInput(folder: string): string {
  return `add ${folder}\nworktree ${folder}\n`;
}

/**
 * The worktree of a watch's line `{"worktree": {...}}`, or null for any
 * other line.
 */
export function watchedWorktree(v: unknown): WatchedWorktree | null {
  const w = typeof v === "object" && v !== null ? (v as { worktree?: unknown }).worktree : null;
  if (typeof w !== "object" || w === null) return null;
  const t = w as Partial<WatchedWorktree>;
  if (typeof t.folder !== "string") return null;
  const text = (x: unknown) => (typeof x === "string" ? x : null);
  const counts = (x: unknown) =>
    Object.fromEntries(
      Object.entries(typeof x === "object" && x !== null ? x : {}).filter(
        (e): e is [string, number] => typeof e[1] === "number",
      ),
    );
  const named = (x: unknown) =>
    Object.fromEntries(
      Object.entries(typeof x === "object" && x !== null ? x : {}).filter(
        (e): e is [string, string] => typeof e[1] === "string",
      ),
    );
  return {
    folder: t.folder,
    repository: text(t.repository),
    top: text(t.top),
    branch: text(t.branch),
    head: text(t.head),
    ahead: counts(t.ahead),
    remotes: named(t.remotes),
  };
}

/**
 * Each remote's GitHub base, from its address as the worktree's line gives
 * it: the address itself is never kept, so one carrying credentials leaves
 * none in the board's state.
 */
export function remoteBases(remotes: Record<string, string>): Remotes {
  return Object.fromEntries(Object.entries(remotes).map(([name, url]) => [name, githubBase(url)]));
}

/** The most the engine reads of a file at once: a read of more rejects. */
export const READ_MOST = 4 * 1024 * 1024;

/** How many of a log's last lines an opened failure shows. */
export const TAIL = 20;

/** A text's last `n` lines, as `tail -n` gives them, with the empty ones left out. */
export function lastLines(text: string, n = TAIL): string[] {
  const lines = text.split("\n");
  if (lines.at(-1) === "") lines.pop();
  return lines.slice(-n).filter((l) => l !== "");
}

/** A conflict by its files and what they are contested with, or null for none. */
export function signature(branch: string, f: Forecast): string | null {
  if (!f.conflict) return null;
  const paths = [...(f.conflict.paths ?? [])].sort().join(",");
  const with_ = f.conflict.with.map((c) => c.id).sort((x, y) => x - y);
  return `${branch}|${paths}|${with_.join(",")}`;
}

/** A submission in a conflict's way, and the worktree it came from where it is known. */
export type InWay = { id: number; worktree?: string };

/** What a conflict is contested with: the submissions, or what the branch landed. */
function inTheWay(branch: string, inWay: readonly InWay[]): string {
  return inWay.length === 0
    ? `what ${branch} has landed`
    : inWay.map((c) => (c.worktree ? `#${c.id} (${c.worktree})` : `#${c.id}`)).join(", ");
}

function contested(branch: string, f: NonNullable<Forecast["conflict"]>): string {
  return inTheWay(branch, forecastInWay(f));
}

/** What an opened conflict shows: its files, what is in the way, and the next step. */
export function conflictLines(
  branch: string,
  paths: readonly string[],
  inWay: readonly InWay[],
): string[] {
  return [
    `files: ${paths.join(", ")}`,
    `in the way: ${inTheWay(branch, inWay)}`,
    `next: take ${branch} into the worktree, resolve and commit, then sluice submit ${branch}`,
  ];
}

/** What is in a RECENT conflict's way, each named with the worktree it came from. */
export function recentInWay(b: OverviewBranch, r: Recent): InWay[] {
  const from = b.recent_from ?? {};
  return (r.with ?? []).map((id) => {
    const worktree = from[String(id)];
    return worktree ? { id, worktree } : { id };
  });
}

/** The row a conflict a forecast found draws under its branch; one with no paths names none. */
export function forecastWords(f: NonNullable<Forecast["conflict"]>): string {
  const paths = f.paths ?? [];
  const more = paths.length > 1 ? ` +${paths.length - 1}` : "";
  return `your work would conflict · ${paths[0] ?? "a file"}${more}`;
}

/** What is in a forecast conflict's way, as the forecast names it. */
export function forecastInWay(f: NonNullable<Forecast["conflict"]>): InWay[] {
  return f.with.map((c) => ({ id: c.id, worktree: c.from.worktree }));
}

/** The toast for a conflict a forecast found. */
export function forecastToast(branch: string, f: NonNullable<Forecast["conflict"]>): string {
  const paths = f.paths ?? [];
  const more = paths.length > 1 ? ` +${paths.length - 1}` : "";
  return `sluice: your work would conflict with ${branch} in ${paths[0] ?? "a file"}${more}`;
}

/** The prompt that tells a session its work has come to conflict. */
export function conflictText(branch: string, f: NonNullable<Forecast["conflict"]>): string {
  return [
    `[sluice] Your work would conflict with ${contested(branch, f)}, in ${(f.paths ?? []).join(", ")}.`,
    `Merge ${branch} into your worktree now and resolve it while it is small (check with \`sluice submit --check ${branch}\`).`,
  ].join(" ");
}

/** The prompt that tells a session the conflict it was told of has cleared. */
export function clearText(branch: string, last: Latest | null): string {
  const again =
    last?.conflict && !last.active && last.branch === branch
      ? ` #${last.id} can be submitted again: \`sluice submit ${branch}\`.`
      : "";
  return `[sluice] Your work no longer conflicts with ${branch} or anything queued.${again}`;
}

/**
 * The reply to `/sluice` that opened the pane: how to close it where it
 * opened, docked beside a full-screen transcript or above the prompt.
 */
export function openedText(isFullscreen: boolean): string {
  return isFullscreen
    ? "sluice's queue is open in a pane. Its close mark or /sluice again closes it."
    : "sluice's queue is open above the prompt. Esc, its close button or /sluice again closes it.";
}

/** The first wait before the watch is started again, and the longest. */
const REWATCH_FIRST = 1000;
const REWATCH_MOST = 60_000;

/**
 * How long to wait before starting `sluice overview --json --watch` again,
 * from the last wait (null before the first) and how long the watch that
 * ended was open, in milliseconds: a second, then twice the last wait, at
 * most a minute. A watch ends only when killed, replaced or its repository
 * is gone, and a new one follows the host's reader.
 *
 * The count starts over only after a watch open a minute: one that prints
 * an error and exits at once, as a sluice whose repository is gone does,
 * would otherwise be started again every second, a faster poll than the
 * one this replaces; this way the board starts about one a minute at most.
 */
export function rewatchWait(last: number | null, open: number): number {
  if (last === null || open >= REWATCH_MOST) return REWATCH_FIRST;
  return Math.min(last * 2, REWATCH_MOST);
}

/** The sluice that first had `overview --watch`, the one place the board names it. */
export const WATCH_SINCE = "0.12";

/**
 * Whether a watch ended because the host's sluice has no watch: clap
 * refusing `overview` as a command or `--watch` as an argument, as a sluice
 * older than 0.12 does.
 */
export function noWatch(stderr: string): boolean {
  return (
    stderr.includes("unrecognized subcommand 'overview'") ||
    stderr.includes("unexpected argument '--watch'")
  );
}

/**
 * The band's one line where the host's sluice has no watch, naming the
 * version it printed (`sluice 0.11.2`), or `this sluice` when it printed none.
 */
export function cannotFollow(version: string | null): string {
  const which = version?.trim() || "this sluice";
  return `can't follow ${which}: it has no watch; the board needs sluice ${WATCH_SINCE} or later`;
}

/**
 * The sluice releases the board runs with, as its `.claude-plugin/sluice.json`
 * names them: from the first that has `sluice inbox --new` and `sluice
 * confirm`, whose inbox alone records an outcome handed over, up to, not
 * including, the first it does not know.
 */
export type Supported = { from: string; before: string };

/** `.claude-plugin/sluice.json` read, or null where it holds no range. */
export function supported(text: string | null): Supported | null {
  try {
    const v = JSON.parse(text ?? "") as Partial<Supported> | null;
    if (v && typeof v.from === "string" && typeof v.before === "string")
      return { from: v.from, before: v.before };
  } catch {
    // No range: the board runs as it always has.
  }
  return null;
}

/**
 * A release's numbers from what `sluice --version` printed, only where its
 * first line is `sluice <x.y.z>`, as each release before the binary named
 * its revision prints it (`sluice 0.56.0`); null where it printed none,
 * names a build of no release (`0.0.0`), or names its revision and its
 * build in place of a version (`sluice revision 8d41b7c, built by rustc
 * 1.99.1 (2026-11-01) for aarch64-apple-darwin`), whose rustc's numbers
 * are no release of sluice's.
 */
export function releaseOf(printed: string | null): number[] | null {
  const first = (printed ?? "").split("\n")[0]?.trim() ?? "";
  const m = /^sluice (\d+\.\d+\.\d+)$/.exec(first);
  return m ? numbersOf(m[1] ?? null) : null;
}

/** A version's three numbers (`0.115.0`); null for none, or `0.0.0`. */
function numbersOf(version: string | null): number[] | null {
  const m = /^(\d+)\.(\d+)\.(\d+)$/.exec(version ?? "");
  if (!m) return null;
  const n = [Number(m[1]), Number(m[2]), Number(m[3])];
  return n.every((x) => x === 0) ? null : n;
}

function before(a: number[], b: number[]): boolean {
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return (a[i] ?? 0) < (b[i] ?? 0);
  return false;
}

/**
 * What the board says, once a session, where the host's sluice is outside
 * `range`, and runs no further: null where it runs with it, or where sluice
 * names no release.
 */
export function unsupported(printed: string | null, range: Supported): string | null {
  const at = releaseOf(printed);
  const from = numbersOf(range.from);
  const upTo = numbersOf(range.before);
  if (!at || !from || !upTo) return null;
  const which = `sluice ${at.join(".")}`;
  if (before(at, from))
    return `the sluice board needs sluice ${range.from} or later, which has \`sluice inbox\`, and this host's is ${which}: it shows nothing and delivers nothing until sluice is upgraded`;
  if (!before(at, upTo))
    return `the sluice board runs with sluice before ${range.before}, and this host's is ${which}: it shows nothing and delivers nothing until the board is updated`;
  return null;
}

/**
 * Why a watch ended with no overview: the command could not be started
 * (`got` null), else sluice's first line on stderr, else its exit, or the
 * signal that ended it.
 */
export function unreadReason(
  got: { exitCode: number | null; signal?: string | null; stderr: string } | null,
): string {
  if (!got) return "the sluice command was not found";
  const line = got.stderr
    .split("\n")
    .map((l) => l.trim())
    .find((l) => l !== "");
  if (line !== undefined) return line;
  return got.exitCode !== null
    ? `sluice overview exited ${got.exitCode}`
    : `sluice overview was ended by ${got.signal ?? "a signal"}`;
}

/**
 * What the pane says under its first line when sluice has records of no
 * branch and the session names none: how a submission gets there.
 */
export function emptyLines(doc: Overview, named: string | null): string[] {
  if (doc.branches.length > 0 || named !== null) return [];
  return [
    "Nothing submitted yet.",
    "When an agent in a worktree runs sluice submit <branch>, its submission shows here until it lands.",
  ];
}

/** `https://github.com/<owner>/<repo>` from a remote's URL, or null off GitHub. */
export function githubBase(url: string): string | null {
  const m = url
    .trim()
    .match(/^(?:https:\/\/|ssh:\/\/git@|git@)github\.com[:/]([^/\s]+)\/([^/\s]+?)(?:\.git)?\/?$/);
  return m ? `https://github.com/${m[1]}/${m[2]}` : null;
}

/** The pull request number of a submission from `pull/<n>`, or null. */
export function pullOf(worktree: string): number | null {
  const m = worktree.match(/^pull\/(\d+)$/);
  return m ? Number(m[1]) : null;
}

/** Each remote's GitHub base as the board resolved it, or null when it is not on GitHub. */
export type Remotes = Record<string, string | null>;

/**
 * Where a branch's landings are on GitHub: its remote's repository, or null
 * for a branch with no remote, which lands in this host's repository alone.
 */
export function commitBase(b: OverviewBranch, remotes: Remotes): string | null {
  return b.remote ? (remotes[b.remote] ?? null) : null;
}

/**
 * Where a branch's pull requests are on GitHub: its remote's repository, or
 * origin's when the overview names none, the repository the board knows best.
 */
export function pullBase(b: OverviewBranch, remotes: Remotes): string | null {
  return remotes[b.remote ?? "origin"] ?? null;
}

/**
 * The pull requests a recent line's own submissions came from: a landing's
 * ids, a blame's or a conflict's id, never what is in a conflict's way.
 */
export function pullsOf(b: OverviewBranch, r: Recent): number[] {
  const own = r.event === "landed" ? (r.ids ?? []) : r.id !== undefined ? [r.id] : [];
  const from = b.recent_from ?? {};
  return own
    .map((id) => from[String(id)])
    .filter((w): w is string => w !== undefined)
    .map(pullOf)
    .filter((n): n is number => n !== null);
}
