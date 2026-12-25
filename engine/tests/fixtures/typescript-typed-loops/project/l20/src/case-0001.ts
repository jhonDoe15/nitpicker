declare let start: any;
declare let all: any;
declare let rows: any;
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
declare let size: any;
declare let i: any;
declare let chunkArray: any;
declare let chunkAsync: any;
declare let toRows: any;
declare let sumOf: any;
declare let toBatchRow: any;
declare let currentBatch: any;
declare let batchJobs: any;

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
  for (let i = 0; i < ids.length; i += 500) { const part = ids.slice(i, i + 500); const values = part.map((id) => ({ id })); await repo.upsert(values).then(use); }
}

export async function case14(this: any) {
  const list = chunkArray(ids, 500); for (const some of list) { const values = some.flat(); await repo.createQueryBuilder("u").where("id in (:...i)", { i: values }).getMany(); }
}

export async function case15(this: any) {
  for (const some of chunk(ids, 500)) { const known = new Set(some); const rows = [...known]; await repo.createQueryBuilder("u").where("id in (:...i)", { i: rows }).getMany(); }
}

export async function case16(this: any) {
  for (const some of chunk(users, 500)) { const params = { ids: some.filter((user) => user.old).map((user) => user.id) }; await repo.createQueryBuilder("u").where("id in (:...ids)", params).getMany(); }
}

export async function case17(this: any) {
  for (const some of chunk(ids, 500)) { const rows = toRows(some); await repo.save(rows); }
}

export async function case18(this: any) {
  let rows; for (const some of chunk(ids, 500)) { rows = some.map((id) => ({ id })); await repo.save(rows); }
}

export async function case19(this: any) {
  for (const some of chunk(ids, 500)) { await repo.manager.transaction(async (trx) => { const rows = some.map((id) => ({ id })); await repo.save(rows); }); }
}

export async function case20(this: any) {
  for (const some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: some.items }).getMany(); }
}

export async function case21(this: any) {
  for (const some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: users.filter((user) => some.includes(user.id)) }).getMany(); }
}

export async function case22(this: any) {
  const list = await chunkAsync(ids); for (const some of list) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: some }).getMany(); }
}

export async function case23(this: any) {
  let list = chunk(ids, 500); for (const some of list) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: some }).getMany(); }
}

export async function case24(this: any) {
  for (const id of ids) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.slice(limit, limit + 100) }).getMany(); }
}

export async function case25(this: any) {
  for (let i = 0; i < users.length; i += 500) { const part = users.slice(i, i + 500).filter(Boolean); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part.map((user) => user.id) }).getMany(); }
}

export async function case26(this: any) {
  for (let i = 0; i < users.length; i += 500) { const wanted = new Set(users.slice(i, i + 500).map((user) => user.id)); await repo.createQueryBuilder("u").where("id in (:...i)", { i: [...wanted] }).getMany(); }
}

export async function case27(this: any) {
  for (const some of chunk(ids, 500)) { const rows = some.items; await repo.createQueryBuilder("u").where("id in (:...i)", { i: rows }).getMany(); }
}

export async function case28(this: any) {
  let some; for (some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: some }).getMany(); }
}

export async function case29(this: any) {
  for (const some of chunk(ids, 500)) { rows = some.map((id) => ({ id })); await repo.createQueryBuilder("u").where("id in (:...i)", { i: some }).getMany(); }
}

export async function case30(this: any) {
  for (const some of chunk(ids, 500)) { const known = all ? some : some.map(String); await repo.createQueryBuilder("u").where("id in (:...i)", { i: known }).getMany(); }
}

export async function case31(this: any) {
  for (const some of chunk(ids, 500)) { const params = { ids: some }; await repo.createQueryBuilder("u").where("id in (:...ids)", params).getMany(); }
}

export async function case32(this: any) {
  for (const some of parts.batches) { await prisma.$executeRaw`delete from users where id = any(${some})`; }
}

export async function case33(this: any) {
  while (ids.length) { const some = { ids: ids.splice(0, 500).map(String) }; await repo.createQueryBuilder("u").where("id in (:...ids)", some).getMany(); }
}

export async function case34(this: any) {
  const jobs = getNextBatch(); for (const job of jobs) { await repo.remove(job.id); }
}

export async function case35(this: any) {
  const jobs = await batchLoad(ids); for (const job of jobs) { await repo.remove(job.id); }
}

export async function case36(this: any) {
  const all = mergeChunks(parts); for (const row of all) { await repo.remove(row.id); }
}

export async function case37(this: any) {
  for (const job of batch) { await repo.createQueryBuilder("u").where("id = :id", { id: job.id }).getOne(); }
}

export async function case38(this: any) {
  for (const id of ids) { await repo.findOne({ where: { code: id.slice(0, 8) } }); }
}

export async function case39(this: any) {
  for (const id of ids) { const code = id.slice(id.indexOf(":") + 1); await repo.createQueryBuilder("u").where("c = :c", { c: code }).getOne(); }
}

export async function case40(this: any) {
  for (let i = 0; i < ids.length; i += 1) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.slice(i, i + 1) }).getOne(); }
}

export async function case41(this: any) {
  while (ids.length) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.splice(0, 1) }).getOne(); }
}

export async function case42(this: any) {
  for (const user of users) { await repo.createQueryBuilder("u").where("id = :id and tag in (:...t)", { id: user.id, t: tags.slice(0, limit) }).getOne(); }
}

export async function case43(this: any) {
  for (const part of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id = :id", { id: part[0] }).getOne(); }
}

export async function case44(this: any) {
  for (const job of jobs) { await repo.createQueryBuilder("u").where("b = :b", { b: batchId(job) }).getOne(); }
}

export async function case45(this: any) {
  for (const some of chunk(ids, 500)) { const first = some[0]; await repo.createQueryBuilder("u").where("id = :i", { i: first }).getOne(); }
}

export async function case46(this: any) {
  for (const some of chunk(ids, 500)) { const values = some.map((id) => id.trim()); for (const value of values) { await repo.createQueryBuilder("u").where("id = :i", { i: value }).getOne(); } }
}

export async function case47(this: any) {
  for (const some of chunk(ids, 500)) { const n = some.length; await repo.createQueryBuilder("u").where("id = :i", { i: n }).getOne(); }
}

export async function case48(this: any) {
  for (const some of chunk(ids, 500)) { const n = sumOf(some); await repo.createQueryBuilder("u").where("id = :i", { i: n }).getOne(); }
}

export async function case49(this: any) {
  for (const row of users) { await repo.createQueryBuilder("u").insert().values(toBatchRow(row)).execute(); }
}

export async function case50(this: any) {
  for (const id of ids) { await repo.createQueryBuilder("u").where("id = :id and b = :b", { id, b: currentBatch() }).getOne(); }
}

export async function case51(this: any) {
  for (const id of ids) { await repo.createQueryBuilder("u").where("id = :id and tag in (:...t)", { id, t: tags.slice(limit, limit + size) }).getOne(); }
}

export async function case52(this: any) {
  for (const user of users) { await repo.createQueryBuilder("u").where("id = :id and tag in (:...t)", { id: user.id, t: tags.slice(limit) }).getOne(); }
}

export async function case53(this: any) {
  const batches = await repo.find(); for (const batch of batches) { await repo.createQueryBuilder("u").where("id = :i", { i: batch.id }).getOne(); }
}

export async function case54(this: any) {
  for (const some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id = :i", { i: some.at(0) }).getOne(); }
}

export async function case55(this: any) {
  for (const some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id = :i", { i: some.length }).getOne(); }
}

export async function case56(this: any) {
  for (const some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id = :i", { i: some.map(String)[0] }).getOne(); }
}

export async function case57(this: any) {
  const runs = batchJobs(ids); for (const run of runs) { await repo.createQueryBuilder("u").where("id = :i", { i: run.id }).getOne(); }
}

export async function case58(this: any) {
  for (const user of users) { const start = [...user.name].slice(0, 5).map(String); await repo.createQueryBuilder("u").where("c in (:...c)", { c: start }).getMany(); }
}

export async function case59(this: any) {
  for (let i = 0; i < ids.length; i += 500) { const first = ids.slice(i, i + 500).map(String)[0]; await repo.createQueryBuilder("u").where("id = :i", { i: first }).getOne(); }
}

export async function case60(this: any) {
  for (let i = 0; i < ids.length; i += 500) { const found = ids.slice(i, i + 500).find(Boolean); await repo.createQueryBuilder("u").where("id = :i", { i: found }).getOne(); }
}

export async function case61(this: any) {
  for (let i = 0; i < ids.length; i += 1) { const one = ids.slice(i, i + 1).map(String); await repo.createQueryBuilder("u").where("id in (:...i)", { i: one }).getMany(); }
}

export async function case62(this: any) {
  for (this.some of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: this.some }).getMany(); }
}

export async function case63(this: any) {
  for (const some of chunk(ids, 500)) { const state = some ? "new" : "old"; await repo.createQueryBuilder("u").where("s = :s", { s: state }).getMany(); }
}

export async function case64(this: any) {
  for (const some of chunk(ids, 500)) { const seen = { [some]: true }; await repo.createQueryBuilder("u").where("s = :s", seen).getMany(); }
}

export async function case65(this: any) {
  for (const some of chunk(ids, 500)) { const size = some.size; await repo.createQueryBuilder("u").where("s = :s", { s: size }).getMany(); }
}

export async function case66(this: any) {
  for (const id of ids) { await prisma.$executeRaw`delete from users where id = ${id}`; }
}

export async function case67(this: any) {
  let list = chunk(ids, 500); list = ids; for (const some of list) { await repo.createQueryBuilder("u").where("id = :i", { i: some }).getOne(); }
}

export async function case68(this: any) {
  batch.forEach(async (job) => { await repo.remove(job.id); });
}
