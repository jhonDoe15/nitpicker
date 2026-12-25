import { In, type Repository } from 'typeorm';
export async function f1(repo: Repository<any>, qb: any, ids: string[]) { return qb.andWhere('item.id IN (:...ids)', { ids: ids.length > 0 ? ids : [''] }).getMany(); }
export async function f2(repo: Repository<any>, qb: any, ids: string[]) { const id = 1; return qb.andWhere('item.id IN (:...ids)', { ids: id ? ids : [''] }).getMany(); }
export async function f3(repo: Repository<any>, qb: any, ids: string[]) { const [rows, total] = await repo.findAndCount({ take: 50, order: { id: 'ASC' } }); log(total); return repo.find({ where: { id: In(rows.map((row) => row.id)) } }); }
export async function f4(repo: Repository<any>, qb: any, ids: string[]) { const { rows } = await repo.findAndCountAll({ limit: 50 }); return repo.find({ where: { id: In(rows.map((row) => row.id)) } }); }
export async function f5(repo: Repository<any>, qb: any) { const { ids } = await repo.findAndCount({ take: 50 }); return repo.find({ where: { id: In(ids) } }); }
export async function f6(repo: Repository<any>, qb: any, ids: string[]) { const rows = await repo.find({ take: Number.MAX_SAFE_INTEGER, order: { id: "ASC" } }); return repo.find({ where: { id: In(rows.map((row) => row.accountId)) } }); }
