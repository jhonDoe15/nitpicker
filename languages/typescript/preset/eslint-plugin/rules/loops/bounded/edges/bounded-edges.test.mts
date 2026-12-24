import { cases, typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule as ioInLoop } from '../../no-io-in-loop.mts';

const ruleTester = typescriptRuleTester();

function reported(messageId = 'query') {
  return (code: string) => ({ code, errors: [{ messageId }] });
}

ruleTester.run('no-io-in-loop: parts of a list', ioInLoop, {
  valid: cases([
    'while (rest.length) { await db.query("d", [rest.slice(0, 500)]).then(use); rest = rest.slice(500); }',
    'while (this.rest.length) { await prisma.$transaction([this.rest.slice(0, 500)]).then(use); this.rest = this.rest.slice(500); }',
    'while (ids.length) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.splice(0, 500) }).getMany(); }',
    'while (ids.length) { const part = ids.slice(0, 500); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part }).getMany(); ids.splice(0, 500); }',
    'for (let i = 0; i < ids.length; i += 500) { try { const part = ids.slice(i, i + 500); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part }).getMany(); } finally { use(i); } }',
    'await Promise.all(starts.map(async (start) => { const part = ids.slice(start, start + 500); await repo.createQueryBuilder("u").where("id in (:...i)", { i: part }).getMany(); }));',
    'for (let i = 0; i < text.length; i += 4000) { await fetch(url, { body: text.slice(i, i + 4000) }); }',
    'const list = _.chunk(ids, 500); for (const some of list) { await repo.findByIds(some); }',
    'const list = splitIntoBatches(ids); list.forEach(async (some) => { await repo.findByIds(some); });',
    'for (const some of await toChunks(ids)) { await repo.findByIds(some); }',
    'const parts = chunk(ids, 500) as string[][]; for (const some of parts) { await repo.findByIds(some); }',
    'for (const part of parts.batches) { await sql`delete from users where id = any(${part})`.execute(db); }',
  ]),
  invalid: [
    ...[
      'const jobs = getNextBatch(); for (const job of jobs) { await repo.remove(job.id); }',
      'const jobs = await batchLoad(ids); for (const job of jobs) { await repo.remove(job.id); }',
      'const all = mergeChunks(parts); for (const row of all) { await repo.remove(row.id); }',
      'for (const job of batch) { await repo.createQueryBuilder("u").where("id = :id", { id: job.id }).getOne(); }',
      'for (const id of ids) { await repo.findOne({ where: { code: id.slice(0, 8) } }); }',
      'for (const id of ids) { const code = id.slice(id.indexOf(":") + 1); await repo.createQueryBuilder("u").where("c = :c", { c: code }).getOne(); }',
      'for (let i = 0; i < ids.length; i += 1) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.slice(i, i + 1) }).getOne(); }',
      'while (ids.length) { await repo.createQueryBuilder("u").where("id in (:...i)", { i: ids.splice(0, 1) }).getOne(); }',
      'for (const user of users) { await repo.createQueryBuilder("u").where("id = :id and tag in (:...t)", { id: user.id, t: tags.slice(0, limit) }).getOne(); }',
      'for (const part of chunk(ids, 500)) { await repo.createQueryBuilder("u").where("id = :id", { id: part[0] }).getOne(); }',
      'for (const job of jobs) { await repo.createQueryBuilder("u").where("b = :b", { b: batchId(job) }).getOne(); }',
    ].map(reported()),
    ...['batch.forEach(async (job) => { await repo.remove(job.id); });'].map(reported()),
  ],
});

ruleTester.run('no-io-in-loop: numbered pages', ioInLoop, {
  valid: cases([
    'for (let page = 1; ; page++) { const rows = await repo.find({ skip: (page - 1) * size, take: size }); if (rows.length < size) break; }',
    'for (let page = 0; ; page = page + 1) { const skip = page * size; const rows = await repo.find({ skip, take: size }); if (rows.length < size) { return; } }',
    'for (let page = 0; ; page++) { const rows = await repo.createQueryBuilder("u").offset(page * 500).limit(500).getMany(); if (!rows.length) break; }',
    'let page = 0; let rows; do { rows = await repo.find({ skip: page * 500, take: 500 }); page++; } while (rows.length === 500);',
    'for (let page = 0; ; page++) { const { items } = await repo.find({ skip: page * 500, take: 500 }); if (items.length === 0) break; }',
    'for (let page = 0; ; page++) { const result = await api.list({ offset: page * 100 }); if (result.data.items.length > 0) { use(result); } else { break; } }',
    'for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); const count = rows.length; if (count < 500) break; }',
    'for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); if (!rows.length) break; await repo.remove(rows); }',
    'for (let offset = 0; offset < total; offset += 500) { await repo.createQueryBuilder("u").offset(offset).limit(500).getMany(); }',
  ]),
  invalid: [
    'for (let i = 0; ; i++) { const rows = await repo.find({ skip: i, take: 1 }); if (!rows.length) break; }',
    'for (let i = 0; ; i++) { const row = await repo.findOne({ skip: i * 1 }); if (!row) break; }',
    'for (let i = 0; i < ids.length; i++) { const rows = await repo.find({ where: { userId: ids[i] }, skip: 0, take: 500 }); use(rows.length); }',
    'for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); use(rows); if (done()) break; }',
    'for (let page = 0; ; page++) { const rows = await repo.find({ skip: page * 500, take: 500 }); if (rows.length) { for (const row of rows) { if (row.last) break; } } }',
    'for (let page = 9; ; page--) { const rows = await repo.find({ skip: page * 500, take: 500 }); if (!rows.length) break; }',
  ].map(reported()),
});

ruleTester.run('no-io-in-loop: worker loops', ioInLoop, {
  valid: cases([
    'while (this.running) { await repo.query("claim"); }',
    'while (this.running && !signal?.aborted) { await repo.query("claim"); }',
    'while (signal.aborted === false) { await repo.query("claim"); }',
    'do { await repo.query("claim"); } while (!this.shouldStop());',
    'for (; !shuttingDown; ) { await repo.query("claim", [new Date()]); }',
    'while (!stopRequested) { const now = Date.now(); await repo.query("claim", [now]); }',
    'while (!stopped) { const now = new Date(); await repo.query("claim", [now]).catch((error) => { log(error); }); }',
  ]),
  invalid: [
    'while (!stopped) { const job = await wait(); await repo.query("done", [job.id]); }',
    'while (!stopped) { await repo.query("done", [ids.pop()]); }',
    'while (!stopped) { await repo.query("done", [ids[i++]]); }',
    'while (!stopped) { await repo.query("done", [ids[0]]); ids.shift(); }',
    'while (!stopped) { await repo.query("done", [this.current]); this.current = follow(); }',
    'while (!stopped) { await repo.query("done", [nextId()]); }',
    'while (!stopped) { const repo = repos.pop(); await repo.query("claim"); }',
    'while (!stopped) { await repo.createQueryBuilder("j").where("id = :id", { id: ids.pop() }).getOne(); }',
    'for (const id of ids) { while (!stopped) { await repo.query("claim", [id]); } }',
    'while (!stopped || queue.length > 0) { await repo.query("claim"); }',
    'while (runningJobs) { await repo.query("claim"); }',
  ].map(reported()),
});
