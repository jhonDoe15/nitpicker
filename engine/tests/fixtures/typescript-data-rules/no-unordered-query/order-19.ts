import { In, Repository } from 'typeorm';
export async function f1(repo, id, n) { const query = repo.createQueryBuilder("u").where("u.active").take(1); const row = await query.getOne(); return row !== null; }
export async function f2(repo, id, n) { const [rows, total] = await repo.findAndCount({ where: { active: true }, take: n }); return rows.length < total; }
export async function f3(repo, id, n) { return repo.createQueryBuilder("u").where("u.id = :id AND u.on = :on", { id }).limit(1).getOne(); }
export async function f4(repo, id, n) { return repo.find({ where: { id }, take: 1 }); }
export async function f5(repo, id, n) { return repo.createQueryBuilder("u").where("u.id = :id OR u.on = :on", { id }).limit(1).getOne(); }
export async function f6(repo, id, n) { return repo.find({ where: { id: In(id) }, take: 1 }); }
export async function f7(repo, id, n) { return repo.find({ where: [{ id }, { parent: id }], take: 1 }); }
export async function f8(repo, id, n) { const rows = await repo.find({ where: { on: false }, take: 500 }); await repo.remove(rows); }
