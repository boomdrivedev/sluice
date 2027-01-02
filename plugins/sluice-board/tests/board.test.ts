import { describe, expect, test } from "claude-code/testing";

import {
  aheadOf,
  bandLines,
  bar,
  cannotFollow,
  checkLines,
  checkRows,
  clearText,
  collectedWords,
  commitBase,
  conflictLines,
  conflictText,
  duration,
  emptyLines,
  errorLine,
  errorMessage,
  failedAfterMerge,
  failedAfterMergeLines,
  failedName,
  finishedWords,
  flakyLines,
  flipped,
  forecastBranch,
  forecastKey,
  forecasts,
  forecastToast,
  forecastWords,
  githubBase,
  heldAll,
  heldLines,
  heldOf,
  heldPlaces,
  hostLine,
  hostLines,
  isMine,
  isOverview,
  lastLines,
  latest,
  learn,
  moving,
  NOT_SET_UP_LINES,
  namedFirst,
  namedLine,
  notSetUp,
  noWatch,
  openedText,
  outcomes,
  progress,
  pullBase,
  pullOf,
  pullsOf,
  recentInWay,
  releaseOf,
  remoteBases,
  rewatchWait,
  shown,
  signature,
  size,
  statusLine,
  submitted,
  supported,
  taskLines,
  unreadReason,
  unsupported,
  WATCH_SINCE,
  watchedWorktree,
  watchInput,
} from "../hooks/board";
import type { Flaky, Mine, Overview, Room } from "../types";
import {
  gib,
  NOW,
  overview,
  withChecks,
  withFailedAfterMerge,
  withHeld,
  withRelease,
  withTasks,
  worktree,
} from "./fixture";

const ME: Mine = { root: "/work/sluice/plugin-board", ids: [], pulls: [] };

describe("the band", () => {
  test("one line per branch with a queue, with the clock against the limit", () => {
    expect(bandLines(overview(), NOW)).toEqual([
      "sluice main · 3 submissions · testing main+#12+#13 2m10s/15m · #14 waiting · last #9 blamed on 4f1c2aa",
    ]);
  });

  test("nothing while no branch has a queue", () => {
    const quiet = overview();
    quiet.branches[0]!.depth = 0;
    quiet.branches[0]!.candidates = [];
    expect(bandLines(quiet, NOW)).toEqual([]);
    expect(bandLines(null, NOW)).toEqual([]);
  });

  test("an overview's error document: its message on one line, and no branch", () => {
    const failed = {
      error: {
        kind: "internal",
        message: "opening the repository at /work/x:\n  it is gone",
        next: [],
      },
    };
    expect(errorLine(failed)).toBe("sluice: opening the repository at /work/x: it is gone");
    expect(errorMessage(failed)).toBe("opening the repository at /work/x: it is gone");
    expect(isOverview(failed)).toBe(false);
    expect(bandLines(failed as never, NOW)).toEqual([]);
    expect(isOverview(overview())).toBe(true);
    expect(errorLine(overview())).toBeNull();
    for (const v of [null, "error", 3, {}, { error: "gone" }, { error: { kind: "internal" } }]) {
      expect(isOverview(v)).toBe(false);
      expect(errorLine(v)).toBeNull();
      expect(errorMessage(v)).toBeNull();
    }
  });

  test("a branch shown in the pane: busy, or an event under a quarter hour old", () => {
    const b = overview().branches[0]!;
    expect(shown(b, NOW)).toBe(true);
    const idle = { ...b, depth: 0, candidates: [], submissions: [], recent: [] };
    expect(shown(idle, NOW)).toBe(false);
    const at = (s: string) => [
      { schema: "sluice/log@1", at: s, event: "landed" as const, ids: [1] },
    ];
    expect(shown({ ...idle, recent: at("2026-10-16T19:40:00Z") }, NOW)).toBe(true);
    expect(shown({ ...idle, recent: at("2026-10-16T19:20:00Z") }, NOW)).toBe(false);
  });

  test("a combination's tasks: how many have ended and a bar, never the tasks", () => {
    expect(bandLines(withTasks(), NOW)).toEqual([
      "sluice main · 3 submissions · testing main+#12+#13 3/5 ▓▓▓▓▓▓░░░░ 2m10s/15m · #14 waiting · last #9 blamed on 4f1c2aa",
    ]);
  });

  test("the bar fills a cell per tenth ended, rounded down", () => {
    expect(bar(0, 5)).toBe("░░░░░░░░░░");
    expect(bar(1, 3)).toBe("▓▓▓░░░░░░░");
    expect(bar(5, 5)).toBe("▓▓▓▓▓▓▓▓▓▓");
    expect(bar(0, 0)).toBe("░░░░░░░░░░");
    expect(progress(overview().branches[0]!.candidates[0]!)).toBeNull();
  });

  test("the task list: ended in the order they ended, then running, then waiting", () => {
    expect(taskLines(withTasks().branches[0]!.candidates[0]!, NOW).map((t) => t.text)).toEqual([
      "✓ sluice:test           1m48s",
      "✓ site:prose         replayed",
      "✓ sluice:tools          2m30s",
      "… sluice:e2e    running 1m12s",
      "· core:test           waiting",
    ]);
  });

  test("a running task's time since it started, or running alone with none", () => {
    const one = (started?: string) =>
      taskLines(
        { tasks: [{ target: "sluice:e2e", state: "running", ...(started ? { started } : {}) }] },
        NOW,
      ).map((t) => t.text);
    expect(one("2026-10-16T19:43:58Z")).toEqual(["… sluice:e2e  running 1m12s"]);
    expect(one()).toEqual(["… sluice:e2e  running"]);
  });

  test("durations", () => {
    expect(duration(45)).toBe("45s");
    expect(duration(130)).toBe("2m10s");
    expect(duration(3780)).toBe("1h03m");
  });
});

describe("rows opened in place", () => {
  test("a press opens a row and a second folds it, the newest 200 kept", () => {
    let list: string[] = [];
    for (let i = 0; i < 201; i++) list = flipped(list, `k${i}`);
    expect(list).toHaveLength(200);
    expect(list[0]).toBe("k1");
    expect(list[199]).toBe("k200");
    expect(flipped(list, "k7")).not.toContain("k7");
    expect(flipped(flipped(list, "k7"), "k7").at(-1)).toBe("k7");
  });
});

describe("agents' checks", () => {
  const BAND =
    "sluice main · 3 submissions · testing main+#12+#13 2m10s/15m · #14 waiting · last #9 blamed on 4f1c2aa";

  test("Held back: the band says it at the end of the branch's line, the status line once", () => {
    const d = withChecks();
    expect(bandLines(d, NOW)).toEqual([`${BAND} · held back by 1 agent's checks`]);
    expect(statusLine(d, learn(d, ME))).toBe(
      "sluice: 3 submissions · yours #13 testing · held back by 1 agent's checks",
    );
  });

  test("two agents' checks", () => {
    const d = withChecks();
    d.branches[0]!.held_by_checks = 2;
    expect(bandLines(d, NOW)).toEqual([`${BAND} · held back by 2 agents' checks`]);
  });

  test("Held back with runs to spare: what sluice decides, whatever the runs", () => {
    const d = withChecks();
    d.room = {
      ...d.room!,
      bound: 3,
      queue: 1,
      sessions: 1,
      cores: { allocation: 12, queue: 8, sessions: 1, reserve: 0, share: 4 },
    };
    expect(bandLines(d, NOW)).toEqual([`${BAND} · held back by 1 agent's checks`]);
  });

  test("Room to spare: every run of max held and no branch held back", () => {
    const d = withChecks();
    d.room = { ...d.room!, bound: 3, queue: 2, sessions: 1 };
    delete d.branches[0]!.held_by_checks;
    expect(bandLines(d, NOW)).toEqual([BAND]);
    expect(statusLine(d, ME)).toBe("sluice: 3 submissions · yours #13 testing");
  });

  test("nothing of checks from a sluice older than held_by_checks", () => {
    const old = withChecks();
    delete old.branches[0]!.held_by_checks;
    delete old.room;
    expect(bandLines(old, NOW)).toEqual([BAND]);
    expect(hostLine(old.room)).toBeNull();
  });

  test("CHECKING: each check going or ended this quarter hour, never as testing", () => {
    const rows = checkRows(withChecks(), NOW);
    expect(rows.map((r) => r.text)).toEqual([
      "fix-cards → main 3/8 ▓▓▓░░░░░░░ 1m10s",
      "e2e-stack → main make e2e 2m00s",
      "done-ok → main 14 passed · reused when submitted",
      "dirty → main 14 passed · not kept: uncommitted changes",
      "broke → main 2 of 14 failed",
    ]);
    expect(rows.map((r) => r.state)).toEqual(["running", "running", "passed", "passed", "failed"]);
    expect(rows.some((r) => /testing/.test(r.text))).toBe(false);
  });

  test("what a CHECKING row opens to: its run's tasks, or why it has none", () => {
    const d = withChecks();
    const of = (name: string) =>
      checkLines(d.sessions.find((s) => s.worktree.endsWith(`/${name}`))!, NOW).map((l) => l.text);
    expect(of("fix-cards")).toHaveLength(8);
    expect(of("fix-cards")[3]).toMatch(/^… t:3\s+running$/);
    expect(of("e2e-stack")).toEqual(["runs make e2e · no tasks"]);
    expect(of("done-ok")).toHaveLength(14);
    const ended = {
      at: "2026-10-16T19:44:00Z",
      head: "e20a6f9b48",
      outcome: "pass" as const,
      recorded: false,
    };
    const w = { worktree: "/w/x", branch: "main" };
    expect(checkLines({ ...w, last_result: { ...ended, kind: "command" } }, NOW)).toEqual([
      { text: "ran a command · no tasks" },
    ]);
    expect(checkLines({ ...w, last_result: { ...ended, kind: "checks" } }, NOW)).toEqual([
      { text: "no tasks reported" },
    ]);
    expect(checkLines({ ...w, run: { started: "2026-10-16T19:45:00Z" } }, NOW)).toEqual([
      { text: "no tasks reported" },
    ]);
  });

  test("a check whose runner gives no tasks shows its time alone", () => {
    const d = withChecks();
    d.sessions = [
      { worktree: "/w/plain", branch: "main", run: { started: "2026-10-16T19:45:00Z" } },
    ];
    expect(checkRows(d, NOW).map((r) => r.text)).toEqual(["plain → main 10s"]);
  });

  test("what a finished check is worth", () => {
    const r = {
      at: "2026-10-16T19:44:00Z",
      head: "e20a6f9b48",
      kind: "checks" as const,
      outcome: "pass" as const,
      recorded: true,
    };
    const passed = (n: number) =>
      Array.from({ length: n }, (_, i) => ({ target: `t:${i}`, state: "passed" as const }));
    // Recorded, but a gate that does not trust its executor.
    expect(finishedWords({ ...r, tasks: passed(14), reused: false })).toBe("14 passed");
    expect(finishedWords({ ...r, tasks: [{ target: "a", state: "replayed" }], reused: true })).toBe(
      "1 passed · reused when submitted",
    );
    // A command's run, and one with no report.
    expect(finishedWords({ ...r, kind: "command", recorded: false })).toBe("passed");
    expect(finishedWords({ ...r, outcome: "timed_out", recorded: false })).toBe("timed out");
    expect(finishedWords({ ...r, outcome: "lost", recorded: false })).toBe("lost");
  });

  /** Three runs of the queue holding eight cores and 12 GiB and an agent's checks one core, of twelve cores and 48 GiB. */
  const room = (): Room => ({
    bound: 6,
    queue: 3,
    sessions: 1,
    reserve: 0,
    cores: { allocation: 12, queue: 8, sessions: 1, reserve: 0, share: 2 },
    memory: { allocation: gib(48), queue: gib(12), sessions: 0 },
    waiting: { queue: 0, sessions: 0 },
    turn: "queue",
  });

  test("The host line: the cores and memory held, then the runs", () => {
    expect(hostLine(room())).toBe("host: 9 of 12 cores and 12G of 48G held · 3 queue · 1 agent");
    expect(hostLine({ ...room(), queue: 0, sessions: 2 })).toBe(
      "host: 9 of 12 cores and 12G of 48G held · 2 agents",
    );
  });

  test("A wait and an agent's turn", () => {
    expect(hostLine({ ...room(), waiting: { queue: 0, sessions: 1 }, turn: "sessions" })).toBe(
      "host: 9 of 12 cores and 12G of 48G held · 3 queue · 1 agent · waiting: 1 agent · an agent's next",
    );
    expect(hostLine({ ...room(), waiting: { queue: 2, sessions: 1 } })).toBe(
      "host: 9 of 12 cores and 12G of 48G held · 3 queue · 1 agent · waiting: 2 combinations, 1 agent",
    );
  });

  test("a wait alone shows the line; no run and no wait, or no cores, shows none", () => {
    const empty = { ...room(), queue: 0, sessions: 0 };
    expect(hostLine({ ...empty, waiting: { queue: 1, sessions: 0 } })).toBe(
      "host: 9 of 12 cores and 12G of 48G held · waiting: 1 combination",
    );
    expect(hostLine(empty)).toBeNull();
    const { cores: _, ...older } = room();
    expect(hostLine(older)).toBeNull();
  });

  test("Memory not declared: a room whose runs hold none says so, never that it is free", () => {
    const declaresNone = {
      ...room(),
      queue: 0,
      sessions: 2,
      cores: { allocation: 12, queue: 0, sessions: 2, reserve: 0, share: 2 },
      memory: { allocation: gib(48), queue: 0, sessions: 0 },
    };
    expect(hostLine(declaresNone)).toBe("host: 2 of 12 cores held, memory not declared · 2 agents");
    expect(heldOf({ cores: 2, memory: 0 }, { cores: 12, memory: gib(48) })).not.toContain("of 48G");
  });

  test("memory as sluice status words it", () => {
    expect([0, 512, 2 ** 10, 2 ** 29, gib(1.5), gib(12), gib(48) + 2 ** 20].map(size)).toEqual([
      "0B",
      "512B",
      "1K",
      "512M",
      "1.5G",
      "12G",
      "48G",
    ]);
  });

  test("times move while a check goes, and stop once none is left to show", () => {
    const d = overview();
    d.branches[0]!.candidates = [];
    expect(moving(d, NOW)).toBe(false);
    expect(moving(withChecks(), NOW)).toBe(true);
    const later = Date.parse("2026-10-16T21:00:00Z");
    const ended = withChecks();
    ended.branches[0]!.candidates = [];
    ended.sessions = ended.sessions.filter((s) => !s.run);
    expect(moving(ended, later)).toBe(false);
  });
});

describe("the branches' order", () => {
  test("the band keeps the overview's order, whatever the names", () => {
    const d = overview();
    const main = d.branches[0]!;
    d.branches = [{ ...main, branch: "release" }, { ...main, branch: "feature/a" }, main];
    expect(bandLines(d, NOW).map((l) => l.split(" · ")[0])).toEqual([
      "sluice release",
      "sluice feature/a",
      "sluice main",
    ]);
  });

  test("a branch named for the session comes first, the rest as the overview has them", () => {
    const d = overview();
    const main = d.branches[0]!;
    d.branches = [{ ...main, branch: "release" }, { ...main, branch: "feature/a" }, main];
    expect(bandLines(d, NOW, "feature/a").map((l) => l.split(" · ")[0])).toEqual([
      "sluice feature/a",
      "sluice release",
      "sluice main",
    ]);
    expect(namedFirst(d.branches, "main").map((b) => b.branch)).toEqual([
      "main",
      "release",
      "feature/a",
    ]);
    expect(namedFirst(d.branches, "hotfix").map((b) => b.branch)).toEqual([
      "release",
      "feature/a",
      "main",
    ]);
    expect(namedFirst(d.branches, null).map((b) => b.branch)).toEqual([
      "release",
      "feature/a",
      "main",
    ]);
  });
});

describe("a branch named for the session", () => {
  test("its queue, its oldest combination under test, and the checks held to it", () => {
    expect(namedLine(withRelease(), "release", NOW)).toBe(
      "release · 3 queued · #12 testing 3/8 · 2 checking",
    );
  });

  test("its oldest combination's minutes when it lists no tasks, and how many more", () => {
    const d = withRelease();
    const b = d.branches[1]!;
    const c = { ...b.candidates[0]!, started: "2026-10-16T19:41:10Z" };
    delete c.tasks;
    b.candidates = [{ ...c, id: "c10", submissions: [14], started: "2026-10-16T19:43:00Z" }, c];
    b.submissions = b.submissions
      .filter((s) => s.id === 12 || s.id === 14)
      .map((s) => ({ ...s, state: "testing" }));
    d.sessions = [];
    expect(namedLine(d, "release", NOW)).toBe("release · #12 testing 4m +1 more");
  });

  test("nothing queued, or no records", () => {
    expect(namedLine(withRelease(), "main", NOW)).toBe("main · nothing queued");
    expect(namedLine(withRelease(), "hotfix", NOW)).toBe("hotfix · no records");
  });

  test("on the status line, after the session's own submissions", () => {
    expect(statusLine(withRelease(), ME, "release", NOW)).toBe(
      "sluice: release · 3 queued · #12 testing 3/8 · 2 checking",
    );
    expect(statusLine(withRelease(), ME, "hotfix", NOW)).toBe("sluice: hotfix · no records");
    expect(statusLine(overview(), learn(overview(), ME), "release", NOW)).toBe(
      "sluice: 3 submissions · yours #13 testing",
    );
    expect(statusLine(withRelease(), ME, null, NOW)).toBe("sluice: 4 submissions");
  });
});

describe("the pane", () => {
  test("the reply to /sluice says how to close it where it opened", () => {
    expect(openedText(false)).toBe(
      "sluice's queue is open above the prompt. Esc, its close button or /sluice again closes it.",
    );
    expect(openedText(true)).toBe(
      "sluice's queue is open in a pane. Its close mark or /sluice again closes it.",
    );
  });

  test("why sluice could not be read: not started, its stderr, else its exit or signal", () => {
    const got = (exitCode: number, stderr: string) => ({ exitCode, stderr });
    expect(unreadReason(null)).toBe("the sluice command was not found");
    expect(unreadReason(got(3, "sluice: not a git repository\n"))).toBe(
      "sluice: not a git repository",
    );
    expect(unreadReason(got(2, "\n  \nsluice: no policy\nmore\n"))).toBe("sluice: no policy");
    expect(unreadReason(got(1, ""))).toBe("sluice overview exited 1");
    expect(unreadReason(got(4, " \n"))).toBe("sluice overview exited 4");
    expect(unreadReason({ exitCode: null, signal: "SIGTERM", stderr: "" })).toBe(
      "sluice overview was ended by SIGTERM",
    );
  });

  test("with no branch and none named, how a submission gets there", () => {
    const none = overview();
    none.branches = [];
    expect(emptyLines(none, null)).toEqual([
      "Nothing submitted yet.",
      "When an agent in a worktree runs sluice submit <branch>, its submission shows here until it lands.",
    ]);
    expect(emptyLines(none, "release")).toEqual([]);
    expect(emptyLines(overview(), null)).toEqual([]);
  });
});

describe("checks that failed after a merge", () => {
  test("a failure is drawn in the herdr popup's words", () => {
    const [main] = withFailedAfterMerge().branches;
    expect(failedAfterMerge(main!).map((f) => failedAfterMergeLines("main", f))).toEqual([
      ["✗ #e2e at 4f1c9ae · app:e2e failed", "sluice status main has its log"],
    ]);
  });

  test("an idle branch with one is shown, and its band says nothing", () => {
    const [main] = withFailedAfterMerge().branches;
    const idle = { ...main!, depth: 0, candidates: [], submissions: [], recent: [] };
    expect(shown(idle, NOW)).toBe(true);
    expect(shown({ ...idle, after_merge: { failed: [] } }, NOW)).toBe(false);
    const { after_merge: _, ...older } = idle;
    expect(shown(older, NOW)).toBe(false);
    expect(bandLines({ ...withFailedAfterMerge(), branches: [idle] }, NOW)).toEqual([]);
  });

  test("an older sluice gives none", () => {
    expect(failedAfterMerge(overview().branches[0]!)).toEqual([]);
  });
});

describe("places held because their release failed", () => {
  // The herdr popup's rows for the same places, line for line.
  const CHECKOUT_48: [string, string] = [
    "✗ sluice/try/main/48 held · failed 4 times · usage: scripts/preview up",
    "sluice release sluice/try/main/48 · --accept-failure frees it without",
  ];
  const UNIT_A: [string, string] = [
    "✗ worktree unit-a held · failed once · rm: cannot remove .stack",
    "sluice release --worktree /work/sluice/unit-a · --accept-failure frees it without",
  ];

  test("a held checkout and a held worktree, in the herdr popup's words", () => {
    expect(heldPlaces(withHeld(), "main").map(heldLines)).toEqual([CHECKOUT_48, UNIT_A]);
  });

  test("another host's checkout is held on it, and released there", () => {
    const doc = withHeld();
    doc.host = "vega";
    const [held, tried] = doc.branches[0]!.held_checkouts!;
    held!.host = "deneb";
    tried!.host = "vega";
    tried!.stopped = true;
    expect(heldPlaces(doc, "main").map(heldLines).slice(0, 2)).toEqual([
      [
        "✗ sluice/try/main/48 held on deneb · failed 4 times · usage: scripts/preview up",
        "on deneb: sluice release sluice/try/main/48 · --accept-failure frees it without",
      ],
      [
        "✗ sluice/try/main/51 held · failed once · busy",
        "sluice release sluice/try/main/51 · --accept-failure frees it without",
      ],
    ]);
  });

  test("an idle branch with a held preview is shown", () => {
    const doc = overview();
    const main = { ...doc.branches[0]!, depth: 0, candidates: [], submissions: [], recent: [] };
    doc.branches = [main];
    doc.previews = [
      {
        name: "preview/4f1c2aa0e1b2",
        branch: "main",
        revision: "4f1c2aa0e1b2c3d4",
        state: "up",
        release_failed: {
          failed: "down: exit 1",
          tries: 3,
          at: "2026-10-16T19:44:00Z",
          stopped: true,
        },
      },
    ];
    expect(heldPlaces(doc, "main").map(heldLines)).toEqual([
      [
        "✗ preview preview/4f1c2aa0e1b2 held · failed 3 times · down: exit 1",
        "sluice release preview/4f1c2aa0e1b2 · --accept-failure frees it without",
      ],
    ]);
    expect(shown(main, NOW)).toBe(false);
    expect(shown(main, NOW, heldPlaces(doc, "main").length)).toBe(true);
  });

  test("one still being tried is not held", () => {
    expect(heldAll(withHeld()).map((p) => p.name)).toEqual([
      "sluice/try/main/48",
      "worktree unit-a",
    ]);
  });

  test("an older sluice gives none, and draws as before", () => {
    expect(heldAll(overview())).toEqual([]);
    expect(bandLines(overview(), NOW)).toEqual([
      "sluice main · 3 submissions · testing main+#12+#13 2m10s/15m · #14 waiting · last #9 blamed on 4f1c2aa",
    ]);
    expect(statusLine(overview(), ME)).toBe("sluice: 3 submissions · yours #13 testing");
  });

  test("the band ends a branch's line with them, and gives one with nothing queued", () => {
    const doc = withHeld();
    doc.sessions = [];
    expect(bandLines(doc, NOW)).toEqual([
      "sluice main · 3 submissions · testing main+#12+#13 2m10s/15m · #14 waiting · last #9 blamed on 4f1c2aa · 1 held: release failed",
    ]);
    const idle = withHeld();
    idle.branches[0] = {
      ...idle.branches[0]!,
      depth: 0,
      candidates: [],
      submissions: [],
      recent: [],
    };
    idle.sessions[0]!.branch = "release";
    expect(bandLines(idle, NOW)).toEqual([
      "sluice main · 0 submissions · 1 held: release failed",
      "sluice release · 0 submissions · 1 held: release failed",
    ]);
  });

  test("the status line counts them, with nothing queued too", () => {
    const quiet = withHeld();
    quiet.branches = [];
    expect(statusLine(quiet, ME)).toBe("sluice: 1 held: release failed");
    const doc = withHeld();
    doc.sessions = [];
    expect(statusLine(doc, learn(doc, ME))).toBe(
      "sluice: 3 submissions · yours #13 testing · 1 held: release failed",
    );
    const elsewhere: Mine = { root: null, ids: [], pulls: [] };
    expect(statusLine(doc, elsewhere, "hotfix", NOW)).toBe(
      "sluice: hotfix · no records · 1 held: release failed",
    );
  });
});

describe("links to pull requests", () => {
  test("a GitHub origin in any spelling", () => {
    for (const url of [
      "https://github.com/agentplot/sluice.git",
      "https://github.com/agentplot/sluice",
      "git@github.com:agentplot/sluice.git",
      "ssh://git@github.com/agentplot/sluice.git\n",
    ]) {
      expect(githubBase(url)).toBe("https://github.com/agentplot/sluice");
    }
    expect(githubBase("https://gitlab.com/agentplot/sluice.git")).toBe(null);
  });

  test("a submission from a pull request", () => {
    expect(pullOf("pull/41")).toBe(41);
    expect(pullOf("plugin-board")).toBe(null);
  });

  const SLUICE = "https://github.com/agentplot/sluice";
  const remotes = {
    origin: "https://github.com/fork-owner/sluice",
    upstream: SLUICE,
    mirror: null,
  };

  test("a landing's commit: at the branch's remote, and nowhere for a branch with none", () => {
    const b = overview().branches[0]!;
    expect(commitBase({ ...b, remote: "origin" }, remotes)).toBe(
      "https://github.com/fork-owner/sluice",
    );
    expect(commitBase({ ...b, remote: "upstream" }, remotes)).toBe(SLUICE);
    expect(commitBase(b, remotes)).toBeNull();
    // A remote off GitHub, and one never resolved.
    expect(commitBase({ ...b, remote: "mirror" }, remotes)).toBeNull();
    expect(commitBase({ ...b, remote: "elsewhere" }, remotes)).toBeNull();
  });

  test("a pull request: at the branch's remote, else at origin", () => {
    const b = overview().branches[0]!;
    expect(pullBase({ ...b, remote: "upstream" }, remotes)).toBe(SLUICE);
    expect(pullBase(b, remotes)).toBe("https://github.com/fork-owner/sluice");
    expect(pullBase({ ...b, remote: "mirror" }, remotes)).toBeNull();
    expect(pullBase(b, {})).toBeNull();
  });

  test("a recent line's pull requests: its own submissions', from where they came", () => {
    const b = {
      ...overview().branches[0]!,
      recent_from: { "11": "pull/41", "12": "unit/a", "9": "pull/40", "217": "pull/39" },
    };
    const landed = {
      at: "2026-10-16T19:41:00Z",
      event: "landed" as const,
      ids: [11, 12],
      to: "9ecc34a1b2",
    };
    expect(pullsOf(b, landed)).toEqual([41]);
    expect(pullsOf(b, { at: "2026-10-16T19:42:00Z", event: "blamed", id: 9 })).toEqual([40]);
    // What is in a conflict's way is not its own.
    const conflict = {
      at: "2026-10-16T19:44:00Z",
      event: "conflict" as const,
      id: 218,
      paths: ["docs/builds.md"],
      with: [217],
    };
    expect(pullsOf(b, conflict)).toEqual([]);
    expect(pullsOf({ ...b, recent_from: { "218": "pull/42" } }, conflict)).toEqual([42]);
    // A sluice older than recent_from, or a line whose ids it lacks.
    expect(pullsOf(overview().branches[0]!, landed)).toEqual([]);
    expect(pullsOf(b, { ...landed, ids: [13] })).toEqual([]);
  });
});

describe("this session's submissions", () => {
  test("matched on from.path, an id it submitted, or its pull request", () => {
    const s = (id: number, worktree: string, path?: string) => ({ id, from: { worktree, path } });
    expect(isMine(s(13, "plugin-board", "/work/sluice/plugin-board"), ME)).toBe(true);
    expect(isMine(s(14, "herdr-panel", "/work/sluice/herdr-panel"), ME)).toBe(false);
    expect(isMine(s(14, "herdr-panel"), { ...ME, ids: [14] })).toBe(true);
    expect(isMine(s(15, "pull/8"), { ...ME, pulls: ["pull/8"] })).toBe(true);
  });

  test("what sluice submit printed names the submission or the pull request", () => {
    expect(submitted("submission 12 to main · nothing queued ahead · commit 4f1c9ae\n")).toEqual({
      ids: [12],
      pulls: [],
    });
    expect(submitted('{"id":7,"branch":"main","ahead":[]}')).toEqual({ ids: [7], pulls: [] });
    expect(
      submitted("pushed plugin-board · opened #8: feat · commit 4f1c9ae\nqueued: next on main\n"),
    ).toEqual({
      ids: [],
      pulls: ["pull/8"],
    });
  });

  test("the status line", () => {
    expect(statusLine(overview(), learn(overview(), ME))).toBe(
      "sluice: 3 submissions · yours #13 testing",
    );
  });
});

describe("outcomes", () => {
  /** The fixture, then #13 blamed. */
  function blamed13(): Overview {
    const d = overview();
    d.branches[0]!.recent.push({
      schema: "sluice/log@1",
      at: "2026-10-16T19:50:00Z",
      event: "blamed",
      id: 13,
      combination: "9a03c1e5d2",
    });
    return d;
  }

  test("a blame of this session's submission the overview before did not show", () => {
    const before = overview();
    const found = outcomes(before, blamed13(), learn(before, ME));
    expect(found).toEqual([
      { branch: "main", id: 13, word: "failed", combination: "9a03c1e5d2", paths: undefined },
    ]);
  });

  test("an outcome the overview before showed already is none", () => {
    const mine = learn(overview(), ME);
    expect(outcomes(blamed13(), blamed13(), mine)).toEqual([]);
  });

  test("another session's landing is not this one's", () => {
    const after = overview();
    after.branches[0]!.recent.push({
      at: "2026-10-16T19:51:00Z",
      event: "landed",
      ids: [14],
      to: "aaaaaaa",
    });
    expect(outcomes(overview(), after, learn(overview(), ME))).toEqual([]);
  });

  test("a failure names the system it failed on", () => {
    expect(failedName({ task: "cli:build", system: "linux-arm64" })).toBe(
      "cli:build (linux-arm64)",
    );
    expect(failedName({ task: "cli:test" })).toBe("cli:test");
  });
});

describe("what sluice inbox printed", () => {
  const LANDED = "[sluice] #13 landed on main as abc1234.\npassed · landed as abc1234";

  test("exit 0 with words: the turn is sluice's words, trailing blank lines trimmed", () => {
    expect(collectedWords({ exitCode: 0, stdout: `${LANDED}\n\n`, stderr: "" })).toEqual({
      text: LANDED,
      toast: null,
    });
  });

  test("exit 0 with nothing: no turn and no toast", () => {
    expect(collectedWords({ exitCode: 0, stdout: "", stderr: "" })).toEqual({
      text: null,
      toast: null,
    });
    expect(collectedWords({ exitCode: 0, stdout: "\n", stderr: "" })).toEqual({
      text: null,
      toast: null,
    });
  });

  test("exit 3: the turn, and a toast of the branch sluice could not read", () => {
    const stderr = "sluice: could not read feature/x's records: it is gone\n";
    expect(collectedWords({ exitCode: 3, stdout: `${LANDED}\n`, stderr })).toEqual({
      text: LANDED,
      toast: "sluice: could not read feature/x's records: it is gone",
    });
  });

  test("a sluice with no inbox: no turn, and a toast in its words", () => {
    const stderr = "error: unrecognized subcommand 'inbox'\n\nUsage: sluice <COMMAND>\n";
    expect(collectedWords({ exitCode: 2, stdout: "", stderr })).toEqual({
      text: null,
      toast:
        "sluice: couldn't collect this session's outcomes: error: unrecognized subcommand 'inbox'",
    });
    expect(collectedWords({ exitCode: 1, stdout: "", stderr: "" })).toEqual({
      text: null,
      toast: "sluice: couldn't collect this session's outcomes: it exited 1",
    });
  });

  test("no run: no turn, and a toast saying so", () => {
    expect(collectedWords(null)).toEqual({
      text: null,
      toast: "sluice: couldn't collect this session's outcomes: it could not be run",
    });
  });
});

describe("a flaky failure", () => {
  test("this run and the run it contradicts, each with its time and host", () => {
    const f: Flaky = {
      here: "pass",
      at: "2026-10-16T19:42:05Z",
      host: "devbox",
      other: {
        outcome: "fail",
        at: "2026-10-16T19:10:30Z",
        branch: "main",
        combination: "4f1c2aa0e1",
        host: "mac-studio",
      },
    };
    expect(flakyLines(f)).toEqual([
      "this run: passed 19:42 on devbox",
      "the run it contradicts: failed 19:10 on mac-studio · main 4f1c2aa",
    ]);
  });

  test("a record from before times and hosts leaves them out", () => {
    // Cast: sluice always wrote the other run's time; a record with none still reads.
    const old = {
      here: "pass",
      other: { outcome: "fail", branch: "main", combination: "4f1c2aa0e1" },
    } as Flaky;
    expect(flakyLines(old)).toEqual([
      "this run: passed",
      "the run it contradicts: failed · main 4f1c2aa",
    ]);
  });
});

describe("hosts", () => {
  const a = {
    host: "box",
    signer: "box",
    held: 1,
    room: 2,
    allocation: { cores: 12, memory: gib(48) },
    holds: { cores: 8, memory: gib(12) },
    lapsed: false,
  };
  const b = {
    host: "gone",
    held: 1,
    room: 0,
    allocation: { cores: 16, memory: gib(64) },
    holds: { cores: 4, memory: gib(8) },
    lapsed: true,
  };

  test("Two hosts and one lapsed: each host's room on its own line", () => {
    expect(hostLines([a, b])).toEqual([
      "host box · 8 of 12 cores and 12G of 48G held",
      "host gone · lapsed",
    ]);
  });

  test("Two live hosts, never summed: each host's room alone, and no host's room read", () => {
    const c = { ...b, host: "other", lapsed: false, room: 9 };
    const lines = hostLines([a, c]);
    expect(lines).toEqual([
      "host box · 8 of 12 cores and 12G of 48G held",
      "host other · 4 of 16 cores and 8G of 64G held",
    ]);
    // No line counts the two hosts' room together.
    expect(lines.some((l) => l.includes("of 28 cores") || l.includes("of 112G"))).toBe(false);
  });

  test("A host whose runs declare no memory: memory not declared, never free", () => {
    expect(hostLines([{ ...a, holds: { cores: 4, memory: 0 } }])).toEqual([
      "host box · 4 of 12 cores held, memory not declared",
    ]);
  });

  test("Every host lapsed: each says so", () => {
    expect(hostLines([{ ...a, lapsed: true }, b])).toEqual([
      "host box · lapsed",
      "host gone · lapsed",
    ]);
  });

  test("an older host's sign of life gives no allocation: its name alone", () => {
    const { allocation: _, holds: __, ...older } = a;
    expect(hostLines([older])).toEqual(["host box"]);
    expect(hostLines([])).toEqual([]);
  });
});

describe("the watch started again", () => {
  test("the wait doubles from a second to a minute for watches that end at once", () => {
    const waits: number[] = [];
    let last: number | null = null;
    for (let i = 0; i < 8; i++) {
      last = rewatchWait(last, 0);
      waits.push(last);
    }
    expect(waits).toEqual([1000, 2000, 4000, 8000, 16000, 32000, 60000, 60000]);
  });

  test("a watch open a minute starts the count over; one open less does not", () => {
    expect(rewatchWait(60000, 600_000)).toBe(1000);
    expect(rewatchWait(4000, 59_999)).toBe(8000);
  });
});

describe("a sluice with no watch", () => {
  test("is told from clap refusing `overview` or `--watch`, and nothing else", () => {
    expect(noWatch("error: unrecognized subcommand 'overview'\n\nUsage: sluice <COMMAND>\n")).toBe(
      true,
    );
    expect(noWatch("error: unexpected argument '--watch' found\n\nUsage: sluice overview\n")).toBe(
      true,
    );
    expect(noWatch("sluice: not a git repository\n")).toBe(false);
    expect(noWatch("error: unexpected argument '--json' found\n")).toBe(false);
    expect(noWatch("")).toBe(false);
  });

  test("the line names the version sluice printed, else this sluice, and the one needed", () => {
    expect(WATCH_SINCE).toBe("0.12");
    expect(cannotFollow("sluice 0.11.2")).toBe(
      "can't follow sluice 0.11.2: it has no watch; the board needs sluice 0.12 or later",
    );
    expect(cannotFollow(" sluice 0.9.0 \n")).toBe(
      "can't follow sluice 0.9.0: it has no watch; the board needs sluice 0.12 or later",
    );
    for (const none of [null, "", "  "])
      expect(cannotFollow(none)).toBe(
        "can't follow this sluice: it has no watch; the board needs sluice 0.12 or later",
      );
  });
});

describe("a repository with no sluice", () => {
  test("is told from an overview with set_up false, and from nothing else", () => {
    const ended: Overview = { ...overview(), branches: [], set_up: false };
    expect(notSetUp(ended)).toBe(true);
    expect(isOverview(ended)).toBe(true);
    expect(notSetUp(overview())).toBe(false);
    expect(notSetUp({ ...overview(), branches: [] })).toBe(false);
    const failed = { error: { kind: "internal", message: "gone", next: [] }, set_up: false };
    for (const v of [failed, { set_up: false }, null, "set_up", {}])
      expect(notSetUp(v)).toBe(false);
  });

  test("the pane says so, and how to set it up", () => {
    expect([...NOT_SET_UP_LINES]).toEqual([
      "sluice isn't set up in this repository.",
      "Ask Claude to set sluice up in this repository.",
    ]);
  });
});

describe("forecasts", () => {
  /** The fixture with #13, this session's, gone from main's queue. */
  function free(): Overview {
    const d = overview();
    d.branches[0]!.submissions = d.branches[0]!.submissions.filter((s) => s.id !== 13);
    return d;
  }
  const landed = { conflict: { paths: ["docs/builds.md"], with: [] }, ahead: [] };
  const queued = {
    conflict: {
      paths: ["docs/builds.md", "docs/identity.md"],
      with: [{ id: 217, from: { agent: "runner", worktree: "feature/runner" } }],
    },
  };

  test("not while a submission of the session's waits or is under test", () => {
    const b = overview().branches[0]!;
    expect(forecasts(b, ME)).toBe(false);
    expect(forecasts(free().branches[0]!, ME)).toBe(true);
    expect(forecasts({ ...free().branches[0]!, at: null }, ME)).toBe(false);
  });

  test("the branch: the latest submission's, else the checkout's, else the only one", () => {
    const d = free();
    const other = { ...d.branches[0]!, branch: "release", submissions: [], recent: [] };
    d.branches.push(other);
    expect(forecastBranch(d, ME)).toBeNull();
    d.sessions = [{ worktree: ME.root!, branch: "release" }];
    expect(forecastBranch(d, ME)?.branch).toBe("release");
    d.branches[0]!.recent.push({
      at: "2026-10-16T19:44:00Z",
      event: "conflict",
      id: 20,
      paths: ["a"],
    });
    expect(forecastBranch(d, { ...ME, ids: [20] })?.branch).toBe("main");
    expect(forecastBranch(free(), ME)?.branch).toBe("main");
  });

  test("the latest submission: in a queue, or named by a recent line", () => {
    const d = free();
    d.branches[0]!.recent.push({
      at: "2026-10-16T19:44:00Z",
      event: "conflict",
      id: 20,
      paths: ["a"],
    });
    expect(latest(d, { ...ME, ids: [20] })).toEqual({
      id: 20,
      branch: "main",
      conflict: true,
      active: false,
    });
    expect(latest(overview(), ME)).toEqual({
      id: 13,
      branch: "main",
      conflict: false,
      active: true,
    });
    expect(latest(free(), ME)).toBeNull();
  });

  test("the key: the head, its count ahead, the branch's revision, the others waiting in order", () => {
    const b = free().branches[0]!;
    expect(forecastKey("h1", 4, b, ME)).toBe("h1 4 9ecc34a1b2 12,14");
    expect(forecastKey("h1", 4, overview().branches[0]!, ME)).toBe("h1 4 9ecc34a1b2 12,14");
  });

  test("a session that commits twice: each commit's line gives a new key, its head and count ahead", () => {
    const b = free().branches[0]!;
    // The watch's lines of the worktree: as it started, then after each commit.
    const lines = [
      { worktree: worktree({ head: "h1", ahead: { main: 1, "bolt/x": 0 } }) },
      { worktree: worktree({ head: "h2", ahead: { main: 2, "bolt/x": 1 } }) },
      { worktree: worktree({ head: "h3", ahead: { main: 3, "bolt/x": 2 } }) },
    ];
    const keys = lines.map((line) => {
      const t = watchedWorktree(JSON.parse(JSON.stringify(line)))!;
      return forecastKey(t.head!, aheadOf(t, b.branch), b, ME);
    });
    expect(keys).toEqual([
      "h1 1 9ecc34a1b2 12,14",
      "h2 2 9ecc34a1b2 12,14",
      "h3 3 9ecc34a1b2 12,14",
    ]);
    // A branch the line counts nothing against has nothing ahead.
    expect(aheadOf(watchedWorktree(lines[0])!, "release")).toBe(0);
  });

  test("a conflict's signature: the files and the submissions, in any order", () => {
    expect(signature("main", { conflict: null })).toBeNull();
    expect(signature("main", queued)).toBe("main|docs/builds.md,docs/identity.md|217");
    const swapped = {
      conflict: { ...queued.conflict, paths: ["docs/identity.md", "docs/builds.md"] },
    };
    expect(signature("main", swapped)).toBe(signature("main", queued));
  });

  test("an opened conflict: its files, what is in the way, and the next step", () => {
    const next = "next: take main into the worktree, resolve and commit, then sluice submit main";
    const b = { ...free().branches[0]!, recent_from: { "217": "feature/runner" } };
    const line = (w: number[]) => ({
      at: "2026-10-16T19:45:00Z",
      event: "conflict" as const,
      id: 218,
      paths: ["docs/builds.md"],
      with: w,
    });
    expect(conflictLines("main", ["docs/builds.md"], recentInWay(b, line([217])))).toEqual([
      "files: docs/builds.md",
      "in the way: #217 (feature/runner)",
      next,
    ]);
    // An id the sluice gave no worktree for is named alone.
    expect(conflictLines("main", ["a", "b"], recentInWay(b, line([217, 219])))).toEqual([
      "files: a, b",
      "in the way: #217 (feature/runner), #219",
      next,
    ]);
    expect(conflictLines("main", ["docs/builds.md"], recentInWay(b, line([])))[1]).toBe(
      "in the way: what main has landed",
    );
    expect(conflictLines("release", ["x"], [])[2]).toBe(
      "next: take release into the worktree, resolve and commit, then sluice submit release",
    );
  });

  test("the turns name the files, what they are contested with, and what to do", () => {
    expect(conflictText("main", landed.conflict)).toBe(
      "[sluice] Your work would conflict with what main has landed, in docs/builds.md. " +
        "Merge main into your worktree now and resolve it while it is small (check with `sluice submit --check main`).",
    );
    expect(conflictText("main", queued.conflict)).toContain(
      "with #217 (feature/runner), in docs/builds.md, docs/identity.md.",
    );
    expect(forecastToast("main", queued.conflict)).toBe(
      "sluice: your work would conflict with main in docs/builds.md +1",
    );
    expect(forecastWords(queued.conflict)).toBe("your work would conflict · docs/builds.md +1");
    expect(forecastWords(landed.conflict)).toBe("your work would conflict · docs/builds.md");
    expect(clearText("main", null)).toBe(
      "[sluice] Your work no longer conflicts with main or anything queued.",
    );
    expect(clearText("main", { id: 220, branch: "main", conflict: true, active: false })).toBe(
      "[sluice] Your work no longer conflicts with main or anything queued. #220 can be submitted again: `sluice submit main`.",
    );
    expect(clearText("main", { id: 220, branch: "main", conflict: false, active: false })).toBe(
      "[sluice] Your work no longer conflicts with main or anything queued.",
    );
  });
});

describe("the watch", () => {
  test("its input: the session's folder to serve, and its worktree to follow", () => {
    expect(watchInput("/w/a")).toBe("add /w/a\nworktree /w/a\n");
  });

  test("a worktree's line, as sluice prints it; nothing from an overview or an error", () => {
    const line = {
      worktree: {
        folder: "/w/a",
        repository: "/r/.git",
        top: "/w/a",
        branch: "unit/a",
        head: "0123456789abcdef0123456789abcdef01234567",
        ahead: { main: 2, "bolt/x": 0 },
        remotes: { origin: "https://github.com/o/r.git" },
      },
    };
    expect(watchedWorktree(line)).toEqual(line.worktree);
    // A detached head in a folder of no repository: its nulls kept.
    expect(
      watchedWorktree({
        worktree: { folder: "/w/b", repository: null, top: null, branch: null, head: null },
      }),
    ).toEqual({
      folder: "/w/b",
      repository: null,
      top: null,
      branch: null,
      head: null,
      ahead: {},
      remotes: {},
    });
    expect(watchedWorktree({ folder: "/w/a", ...overview() })).toBeNull();
    expect(watchedWorktree({ error: { message: "gone" } })).toBeNull();
    expect(watchedWorktree(null)).toBeNull();
  });

  test("each remote's GitHub base, never its address", () => {
    expect(
      remoteBases({
        origin: "git@github.com:agentplot/sluice.git",
        upstream: "https://x-access-token:secret@github.com/agentplot/sluice.git",
        mirror: "https://git.example.test/sluice.git",
      }),
    ).toEqual({ origin: "https://github.com/agentplot/sluice", upstream: null, mirror: null });
  });
});

describe("a log's last lines", () => {
  test("the last 20, as tail gives them, the empty ones left out", () => {
    const text = `${Array.from({ length: 30 }, (_, i) => `line ${i + 1}`).join("\n")}\n`;
    expect(lastLines(text)).toEqual(Array.from({ length: 20 }, (_, i) => `line ${i + 11}`));
    expect(lastLines("first\n\nlast line")).toEqual(["first", "last line"]);
    expect(lastLines("")).toEqual([]);
  });
});

describe("the releases of sluice the board runs with", () => {
  const range = { from: "0.55.0", before: "1.0.0" };
  test("its manifest's range, and none where it names none", () => {
    expect(supported('{ "from": "0.55.0", "before": "1.0.0" }')).toEqual(range);
    expect(supported('{ "from": "0.55.0" }')).toBeNull();
    expect(supported("not json")).toBeNull();
    expect(supported(null)).toBeNull();
  });
  test("a release from what sluice printed; none for a build of no release", () => {
    expect(releaseOf("sluice 0.56.0")).toEqual([0, 56, 0]);
    expect(releaseOf("sluice 0.0.0")).toBeNull();
    expect(releaseOf("sluice")).toBeNull();
    expect(releaseOf(null)).toBeNull();
  });
  test("older than its inbox, or as new as the first it does not know: said; between: runs", () => {
    expect(unsupported("sluice 0.54.9", range)).toBe(
      "the sluice board needs sluice 0.55.0 or later, which has `sluice inbox`, and this host's is sluice 0.54.9: it shows nothing and delivers nothing until sluice is upgraded",
    );
    expect(unsupported("sluice 0.55.0", range)).toBeNull();
    expect(unsupported("sluice 0.99.12", range)).toBeNull();
    expect(unsupported("sluice 1.0.0", range)).toBe(
      "the sluice board runs with sluice before 1.0.0, and this host's is sluice 1.0.0: it shows nothing and delivers nothing until the board is updated",
    );
    expect(unsupported("sluice 0.0.0", range)).toBeNull();
    expect(unsupported(null, range)).toBeNull();
  });
  test("a sluice that names its revision", () => {
    const revision =
      "sluice revision 8d41b7c, built by rustc 1.99.1 (2026-11-01) for aarch64-apple-darwin";
    const inbox = { from: "0.115.0", before: "1.0.0" };
    expect(releaseOf(revision)).toBeNull();
    expect(unsupported(revision, inbox)).toBeNull();
    expect(unsupported("sluice 0.114.0", inbox)).toBe(
      "the sluice board needs sluice 0.115.0 or later, which has `sluice inbox`, and this host's is sluice 0.114.0: it shows nothing and delivers nothing until sluice is upgraded",
    );
  });
});
