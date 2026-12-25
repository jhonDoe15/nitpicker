import { Repository } from 'typeorm';
export async function f1(repo, name, n) { const rows = await repo.find({ where: { name }, take: 100 }); await repo.update(rows.map((row) => row.id), { name: "gone" }); }
export async function f2(repo, name, n) { const rows = await repo.find({ where: { name }, take: 100 }); await repo.update(rows.map((row) => row.id), n); }
export async function f3(repo, name, n) { const rows = await repo.find({ where: { name }, take: 100 }); for (const row of rows) await repo.update({ id: row.id }, { name: n }); }
export async function f4(repo, name, n) { while (n) { const [row] = await repo.find({ where: { name }, take: 1 }); if (!row) return; await repo.delete(row.id); } }
export async function f5(repo, name, n) { const rows = await repo.find({ where: { name }, take: 100 }); await repo.update(rows.map((row) => row.id), { seen: true }); }
export async function f6(repo, name, n) { const [row] = await repo.find({ where: { name }, take: 1 }); await repo.update(row.id, { name: n }); }
