declare let db: any;
declare let prisma: any;
declare let repo: any;
declare let ids: any;
declare let rest: any;
declare let text: any;
declare let url: any;
declare let starts: any;
declare let _: any;
declare let chunk: any;
declare let splitIntoBatches: any;
declare let toChunks: any;
declare let parts: any;
declare let sql: any;
declare let use: any;
declare let getNextBatch: any;
declare let batchLoad: any;
declare let mergeChunks: any;
declare let batch: any;
declare let users: any;
declare let tags: any;
declare let limit: any;
declare let jobs: any;
declare let batchId: any;
declare let i: any;

export async function case1(this: any) {
  while (rest.length) { await db.query("d", [rest.slice(0, 500)]).then(use); rest = rest.slice(500); }
}

export async function case2(this: any) {
  while (this.rest.length) { await prisma.$transaction([this.rest.slice(0, 500)]).then(use); this.rest = this.rest.slice(500); }
}

export async function case3(this: any) {
  while (ids.length) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.splice(0, 500) }).getMany(); }
}

export async function case4(this: any) {
  while (ids.length) { const part = ids.slice(0, 500); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part }).getMany(); ids.splice(0, 500); }
}

export async function case5(this: any) {
  for (let i = 0; i < ids.length; i += 500) { try { const part = ids.slice(i, i + 500); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part }).getMany(); } finally { use(i); } }
}

export async function case6(this: any) {
  await Promise.all(starts.map(async (start) => { const part = ids.slice(start, start + 500); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part }).getMany(); }));
}

export async function case7(this: any) {
  for (let i = 0; i < text.length; i += 4000) { await fetch(url, { body: text.slice(i, i + 4000) }); }
}

export async function case8(this: any) {
  const list = _.chunk(ids, 500); for (const some of list) { await repo.findByIds(some); }
}

export async function case9(this: any) {
  const list = splitIntoBatches(ids); list.forEach(async (some) => { await repo.findByIds(some); });
}

export async function case10(this: any) {
  for (const some of await toChunks(ids)) { await repo.findByIds(some); }
}

export async function case11(this: any) {
  const parts = chunk(ids, 500) as string[][]; for (const some of parts) { await repo.findByIds(some); }
}

export async function case12(this: any) {
  for (const part of parts.batches) { await sql`delete from users where id = any(${part})`.execute(db); }
}

export async function case13(this: any) {
  const jobs = getNextBatch(); for (const job of jobs) { await repo.remove(job.id); }
}

export async function case14(this: any) {
  const jobs = await batchLoad(ids); for (const job of jobs) { await repo.remove(job.id); }
}

export async function case15(this: any) {
  const all = mergeChunks(parts); for (const row of all) { await repo.remove(row.id); }
}

export async function case16(this: any) {
  for (const job of batch) { await repo.createQueryBuilder("u").where("id = :id", { id: job.id }).getOne(); }
}

export async function case17(this: any) {
  for (const id of ids) { await repo.findOne({ where: { code: id.slice(0, 8) } }); }
}

export async function case18(this: any) {
  for (const id of ids) { const code = id.slice(id.indexOf(":") + 1); await repo.createQueryBuilder("u").where("c = :c", { c: code }).getOne(); }
}

export async function case19(this: any) {
  for (let i = 0; i < ids.length; i += 1) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.slice(i, i + 1) }).getOne(); }
}

export async function case20(this: any) {
  while (ids.length) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.splice(0, 1) }).getOne(); }
}

export async function case21(this: any) {
  for (const user of users) { await repo.createQueryBuilder("u").where("id = :id and tag in (:...t)", { id: user.id, t: tags.slice(0, limit) }).getOne(); }
}

export async function case22(this: any) {
  for (const part of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id = :id", { id: part[0] }).getOne(); }
}

export async function case23(this: any) {
  for (const job of jobs) { await repo.createQueryBuilder("u").where("b = :b", { b: batchId(job) }).getOne(); }
}

export async function case24(this: any) {
  batch.forEach(async (job) => { await repo.remove(job.id); });
}
