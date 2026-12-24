declare let last: any;
declare let repo: any;
declare let ids: any;
declare let sql: any;
declare let use: any;
declare let limit: any;
declare let jobs: any;
declare let done: any;
declare let signal: any;
declare let shuttingDown: any;
declare let stopRequested: any;
declare let stopped: any;
declare let log: any;
declare let i: any;
declare let follow: any;
declare let nextId: any;
declare let repos: any;
declare let queue: any;
declare let runningJobs: any;
declare let claim: any;

export async function case1(this: any) {
  while (this.running) { await repo.query("claim"); }
}

export async function case2(this: any) {
  while (this.running && !signal?.aborted) { await repo.query("claim"); }
}

export async function case3(this: any) {
  while (signal.aborted === false) { await repo.query("claim"); }
}

export async function case4(this: any) {
  do { await repo.query("claim"); } while (!this.shouldStop());
}

export async function case5(this: any) {
  for (; !shuttingDown; ) { await repo.query("claim", [new Date()]); }
}

export async function case6(this: any) {
  while (!stopRequested) { const now = Date.now(); await repo.query("claim", [now]); }
}

export async function case7(this: any) {
  while (!stopped) { const now = new Date(); await repo.query("claim", [now]).catch((error) => { log(error); }); }
}

export async function case8(this: any) {
  while (!stopped) { const claimed = await repo.query("claim", { claimed: false }); use(claimed); }
}

export async function case9(this: any) {
  while (!stopped) { const status = "new"; const task = await repo.query("claim", { status }); use(task); }
}

export async function case10(this: any) {
  while (!stopped) { const cutoff = new Date(Date.now() - 1000); await repo.query("expire", { cutoff }); }
}

export async function case11(this: any) {
  while (!stopped) { const current = repo; await current.query("claim"); }
}

export async function case12(this: any) {
  while (!stopped) { const job = await claim(); await repo.query("done", [job.id]); }
}

export async function case13(this: any) {
  while (!stopped) { const job = await sql`select claim()`; await repo.query("done", [job.id]); }
}

export async function case14(this: any) {
  while (!stopped) { const { id } = await queue.take(); await repo.query("done", [id]); }
}

export async function case15(this: any) {
  let job; while (!stopped) { job = await claim(limit); if (job) { await repo.query("done", [job.id]); } }
}

export async function case16(this: any) {
  while (!stopped) { this.current = await claim(); await repo.query("done", [this.current]); }
}

export async function case17(this: any) {
  while (!stopped) { const job = await claim(); const id = job.id; await repo.query("done", { id }); }
}

export async function case18(this: any) {
  while (!stopped) { const job = await claim(); const { id } = job; const key = { id }; await repo.query("done", [key.id]); }
}

export async function case19(this: any) {
  while (!stopped) { await repo.query("done", [ids.pop()]); }
}

export async function case20(this: any) {
  while (!stopped) { await repo.query("done", [ids[i++]]); }
}

export async function case21(this: any) {
  while (!stopped) { await repo.query("done", [ids[0]]); ids.shift(); }
}

export async function case22(this: any) {
  while (!stopped) { await repo.query("done", [this.current]); this.current = follow(); }
}

export async function case23(this: any) {
  while (!stopped) { await repo.query("done", [nextId()]); }
}

export async function case24(this: any) {
  while (!stopped) { const repo = repos.pop(); await repo.query("claim"); }
}

export async function case25(this: any) {
  while (!stopped) { await repo.createQueryBuilder("j").where("id = :id", { id: ids.pop() }).getOne(); }
}

export async function case26(this: any) {
  for (const id of ids) { while (!stopped) { await repo.query("claim", [id]); } }
}

export async function case27(this: any) {
  while (!stopped || queue.length > 0) { await repo.query("claim"); }
}

export async function case28(this: any) {
  while (runningJobs) { await repo.query("claim"); }
}

export async function case29(this: any) {
  while (!stopped) { const jobs = await claim(); for (const job of jobs) { await repo.query("done", [job.id]); } }
}

export async function case30(this: any) {
  while (!stopped) { const id = ids.pop(); await repo.query("done", [id]); }
}

export async function case31(this: any) {
  while (!stopped) { const id = ids[i++]; await repo.query("done", [id]); }
}

export async function case32(this: any) {
  while (!stopped) { const id = ids.shift(); const job = await claim(id); await repo.query("done", [job.id]); }
}

export async function case33(this: any) {
  while (!stopped) { const job = await claim(ids.shift()); await repo.query("done", [job.id]); }
}

export async function case34(this: any) {
  let last; while (!stopped) { last = await follow(last); await repo.query("done", [last]); }
}

export async function case35(this: any) {
  while (!stopped) { const id = nextId(); await repo.query("done", [id]); }
}

export async function case36(this: any) {
  while (!stopped) { const id = follow.id; await repo.query("done", [id]); follow.id = id + 1; }
}

export async function case37(this: any) {
  while (!stopped) { const { id } = follow; await repo.query("done", [id]); follow.id += 1; }
}

export async function case38(this: any) {
  let job = claim(); while (!stopped) { const id = job.id; await repo.query("done", [id]); job = job.next; }
}

export async function case39(this: any) {
  for (const id of ids) { while (!stopped) { const job = await claim(id); await repo.query("done", [job.id]); } }
}
