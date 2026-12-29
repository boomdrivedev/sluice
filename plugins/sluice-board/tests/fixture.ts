import type { Overview, OverviewTask, WatchedWorktree } from "../types";

/** 2026-10-16T19:45:10Z: 130 s after the combination under test started. */
export const NOW = Date.parse("2026-10-16T19:45:10Z");

/**
 * The worktree `/work/sluice/plugin-board` as `sluice overview --json --watch
 * --stdin` follows it, `over` it: its branch at `h1`, with nothing ahead of
 * main, and origin on GitHub.
 */
export function worktree(over: Partial<WatchedWorktree> = {}): WatchedWorktree {
  return {
    folder: "/work/sluice/plugin-board",
    repository: "/work/sluice/sluice.git",
    top: "/work/sluice/plugin-board",
    branch: "plugin-board",
    head: "h1",
    ahead: { main: 0 },
    remotes: { origin: "git@github.com:agentplot/sluice.git" },
    ...over,
  };
}

/** A repository with main testing #12 + #13, #14 queued, and a recent blame. */
export function overview(): Overview {
  return {
    schema: "sluice/overview@1",
    host: "mac-studio",
    repository: "/work/sluice/sluice.git",
    at: "2026-10-16T19:45:10Z",
    branches: [
      {
        branch: "main",
        at: "9ecc34a1b2",
        version: 57,
        window: 1,
        parallel: 4,
        depth: 3,
        candidates: [
          {
            id: "c41",
            submissions: [12, 13],
            revision: "e20a6f9b48",
            state: "testing",
            started: "2026-10-16T19:43:00Z",
            limit: 900,
            targets: ["#check-fast", "#check-tools"],
            executor: "sandbox",
            ran: 0,
            replayed: 0,
            failed: [],
          },
        ],
        submissions: [
          {
            id: 12,
            state: "testing",
            from: {
              agent: "claude",
              worktree: "overview-docs",
              path: "/work/sluice/overview-docs",
            },
          },
          {
            id: 13,
            state: "testing",
            from: { agent: "claude", worktree: "plugin-board", path: "/work/sluice/plugin-board" },
          },
          { id: 14, state: "queued", from: { agent: "herdr", worktree: "pull/41" } },
        ],
        recent: [
          {
            schema: "sluice/log@1",
            at: "2026-10-16T19:41:00Z",
            event: "landed",
            ids: [11],
            to: "9ecc34a1b2",
          },
          {
            schema: "sluice/log@1",
            at: "2026-10-16T19:42:00Z",
            event: "blamed",
            id: 9,
            combination: "4f1c2aa0e1",
          },
        ],
      },
    ],
    sessions: [],
    previews: [],
  };
}

/**
 * The same, with main's combination 3 of its 5 tasks through, as moon says,
 * and `sluice:e2e` running for 72 s.
 */
export function withTasks(): Overview {
  const doc = overview();
  doc.branches[0]!.candidates[0]!.tasks = [
    {
      target: "sluice:tools",
      state: "passed",
      started: "2026-10-16T19:42:30Z",
      ended: "2026-10-16T19:45:00Z",
      exit: 0,
    },
    {
      target: "sluice:test",
      state: "passed",
      started: "2026-10-16T19:43:00Z",
      ended: "2026-10-16T19:44:48Z",
      exit: 0,
    },
    { target: "core:test", state: "waiting" },
    { target: "sluice:e2e", state: "running", started: "2026-10-16T19:43:58Z" },
    { target: "site:prose", state: "replayed", ended: "2026-10-16T19:44:54Z" },
  ];
  return doc;
}

/**
 * The fixture with #218, from `design-runner`, removed from main for a
 * conflict in `docs/builds.md` with the submissions `with`; #217 came from
 * `feature/runner`.
 */
export function withConflict(with_: number[] = [217]): Overview {
  const doc = overview();
  const main = doc.branches[0]!;
  main.recent.push({
    schema: "sluice/log@1",
    at: "2026-10-16T19:44:00Z",
    event: "conflict",
    id: 218,
    paths: ["docs/builds.md"],
    with: with_,
  });
  main.recent_from = {
    "9": "fix-cards",
    "11": "unit/a",
    "217": "feature/runner",
    "218": "design-runner",
  };
  return doc;
}

/**
 * The fixture with main on `remote`, #11 and #12 landed together, #11 from
 * `pull/41` and #12 from `unit/a`, and #9, from `pull/40`, blamed; with no
 * `recent_from` when `from` is false, as a sluice older than it gives.
 */
export function withLinks(remote?: string, from = true): Overview {
  const doc = overview();
  const main = doc.branches[0]!;
  if (remote) main.remote = remote;
  main.recent[0]!.ids = [11, 12];
  if (from) main.recent_from = { "9": "pull/40", "11": "pull/41", "12": "unit/a" };
  return doc;
}

/**
 * The fixture with previews of main at 4f1c2aa: one up with `web` at
 * `web`, and one whose policy names no addresses.
 */
export function withPreviews(web = "https://web-4f1c2aa.example.test"): Overview {
  const doc = overview();
  doc.previews = [
    {
      name: "preview/4f1c2aa0e1b2",
      branch: "main",
      revision: "4f1c2aa0e1b2c3d4",
      state: "up",
      addresses: { web },
    },
    {
      name: "preview/9ecc34a1b2c3",
      branch: "main",
      revision: "9ecc34a1b2c3d4e5",
      state: "starting",
    },
  ];
  return doc;
}

/** `n` finished tasks of a check, the first `failed` of them failed. */
function finished(n: number, failed = 0): OverviewTask[] {
  return Array.from({ length: n }, (_, i) => ({
    target: `t:${i}`,
    state: i < failed ? ("failed" as const) : ("passed" as const),
  }));
}

/** `n` GiB in bytes. */
export const gib = (n: number): number => n * 2 ** 30;

/**
 * The fixture with agents' checks: main tests one combination of a window
 * of 3 with #14 waiting, and an agent's checks hold the last of the host's
 * eight cores, so sluice says they hold the queue back. Two checks go,
 * three ended this quarter hour, one ended long ago, and one worktree is
 * only warned of.
 */
export function withChecks(): Overview {
  const doc = overview();
  doc.branches[0]!.window = 3;
  doc.branches[0]!.held_by_checks = 1;
  doc.room = {
    bound: 2,
    queue: 1,
    sessions: 1,
    reserve: 0,
    cores: { allocation: 8, queue: 4, sessions: 4, reserve: 0, share: 4 },
    memory: { allocation: gib(32), queue: gib(4), sessions: 0 },
    waiting: { queue: 0, sessions: 0 },
    turn: "queue",
  };
  const ports = { web: "4001" };
  const tasks: OverviewTask[] = [
    ...finished(3),
    { target: "t:3", state: "running" },
    ...Array.from({ length: 4 }, (_, i) => ({ target: `t:${4 + i}`, state: "waiting" as const })),
  ];
  const result = (at: string, outcome: "pass" | "fail", more: object) => ({
    at,
    head: "e20a6f9b48",
    kind: "checks" as const,
    outcome,
    recorded: true,
    ...more,
  });
  doc.sessions = [
    {
      worktree: "/work/sluice/fix-cards",
      branch: "main",
      ports,
      run: { started: "2026-10-16T19:44:00Z", tasks },
    },
    {
      worktree: "/work/sluice/e2e-stack",
      branch: "main",
      ports,
      run: { started: "2026-10-16T19:43:10Z", command: "make e2e" },
    },
    {
      worktree: "/work/sluice/done-ok",
      branch: "main",
      ports,
      last_result: result("2026-10-16T19:43:10Z", "pass", {
        tasks: finished(14),
        reused: true,
      }),
    },
    {
      worktree: "/work/sluice/dirty",
      branch: "main",
      ports,
      last_result: result("2026-10-16T19:44:10Z", "pass", {
        recorded: false,
        tasks: finished(14),
        reused: false,
      }),
    },
    {
      worktree: "/work/sluice/broke",
      branch: "main",
      ports,
      last_result: result("2026-10-16T19:44:30Z", "fail", {
        tasks: finished(14, 2),
        reused: false,
      }),
    },
    {
      worktree: "/work/sluice/long-ago",
      branch: "main",
      ports,
      last_result: result("2026-10-16T19:20:00Z", "pass", { tasks: finished(5), reused: true }),
    },
    { worktree: "/work/sluice", branch: "main", holds_queued_branch: "main" },
  ];
  return doc;
}

/**
 * main idle, and release, whose submissions come from other worktrees, as
 * an orchestrator's agents make them: #12 under test with 3 of its 8 tasks
 * ended, #13 to #15 queued, and two agents' checks held to it. The herdr
 * plugin's tests name the same branch and expect the same words.
 */
export function withRelease(): Overview {
  const doc = overview();
  const main = doc.branches[0]!;
  const task = (i: number, state: OverviewTask["state"]): OverviewTask => ({
    target: `t${i}:test`,
    state,
  });
  doc.branches = [
    { ...main, depth: 0, candidates: [], submissions: [], recent: [] },
    {
      branch: "release",
      at: "9ecc34a1b2",
      version: 3,
      window: 1,
      parallel: 1,
      depth: 4,
      candidates: [
        {
          id: "c9",
          submissions: [12],
          revision: "x",
          state: "testing",
          started: "2026-10-16T19:42:00Z",
          limit: 900,
          targets: ["#check-fast"],
          executor: "sandbox",
          ran: 0,
          replayed: 0,
          failed: [],
          tasks: [0, 1, 2, 3, 4, 5, 6, 7].map((i) => task(i, i < 3 ? "passed" : "waiting")),
        },
      ],
      submissions: [12, 13, 14, 15].map((id) => ({
        id,
        state: id === 12 ? "testing" : "queued",
        from: { agent: "unit", worktree: `u${id}`, path: `/elsewhere/u${id}` },
      })),
      recent: [],
    },
  ];
  doc.sessions = [1, 2].map((i) => ({
    worktree: `/elsewhere/u${i}`,
    branch: "release",
    run: { started: "2026-10-16T19:44:00Z" },
  }));
  return doc;
}

/**
 * The fixture with `#e2e` of main's list failed at the merge 4f1c9ae and not
 * passed since. The herdr plugin's tests name the same failure and expect the
 * same words.
 */
export function withFailedAfterMerge(): Overview {
  const doc = overview();
  doc.branches[0]!.after_merge = {
    failed: [
      {
        check: "#e2e",
        revision: "4f1c9ae2b7d05c3e8a61f94d20b8e7c3a5d6f018",
        why: "app:e2e failed",
      },
    ],
  };
  return doc;
}

/**
 * The fixture with main's checkout sluice/try/main/48 held after four
 * failed releases, sluice/try/main/51 still being tried, and the worktree
 * unit-a, whose runs are held to main, held after its one. The herdr
 * plugin's tests name the same places and expect the same words.
 */
export function withHeld(): Overview {
  const doc = overview();
  doc.branches[0]!.held_checkouts = [
    {
      place: "sluice/try/main/48",
      failed: "the release command ended exit status: 2\nusage: scripts/preview up",
      tries: 4,
      at: "2026-10-16T19:40:00Z",
      stopped: true,
    },
    {
      place: "sluice/try/main/51",
      failed: "busy",
      tries: 1,
      at: "2026-10-16T19:44:00Z",
      stopped: false,
    },
  ];
  doc.sessions = [
    {
      worktree: "/work/sluice/unit-a",
      branch: "main",
      ports: {},
      release_failed: {
        failed: "a\nrm: cannot remove .stack",
        tries: 1,
        at: "2026-10-16T19:41:00Z",
        stopped: true,
      },
    },
  ];
  return doc;
}
