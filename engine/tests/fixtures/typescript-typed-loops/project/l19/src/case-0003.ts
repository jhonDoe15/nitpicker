declare let repo: any;
declare let ids: any;
declare let done: any;
declare let signal: any;
declare let shuttingDown: any;
declare let stopRequested: any;
declare let stopped: any;
declare let wait: any;
declare let log: any;
declare let i: any;
declare let follow: any;
declare let nextId: any;
declare let repos: any;
declare let queue: any;
declare let runningJobs: any;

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
  while (!stopped) { const job = await wait(); await repo.query("done", [job.id]); }
}

export async function case9(this: any) {
  while (!stopped) { await repo.query("done", [ids.pop()]); }
}

export async function case10(this: any) {
  while (!stopped) { await repo.query("done", [ids[i++]]); }
}

export async function case11(this: any) {
  while (!stopped) { await repo.query("done", [ids[0]]); ids.shift(); }
}

export async function case12(this: any) {
  while (!stopped) { await repo.query("done", [this.current]); this.current = follow(); }
}

export async function case13(this: any) {
  while (!stopped) { await repo.query("done", [nextId()]); }
}

export async function case14(this: any) {
  while (!stopped) { const repo = repos.pop(); await repo.query("claim"); }
}

export async function case15(this: any) {
  while (!stopped) { await repo.createQueryBuilder("j").where("id = :id", { id: ids.pop() }).getOne(); }
}

export async function case16(this: any) {
  for (const id of ids) { while (!stopped) { await repo.query("claim", [id]); } }
}

export async function case17(this: any) {
  while (!stopped || queue.length > 0) { await repo.query("claim"); }
}

export async function case18(this: any) {
  while (runningJobs) { await repo.query("claim"); }
}
