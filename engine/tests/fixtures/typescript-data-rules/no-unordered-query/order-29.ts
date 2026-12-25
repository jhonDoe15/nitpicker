import { In, Repository } from 'typeorm';
export async function f1(source, ctx, n) { const rows = await source.getRepository(ctx, Session).createQueryBuilder("s").where("s.old").take(n).getMany(); await source.getRepository(ctx, Session).remove(rows); }
export async function f2(source, ctx, n) { const rows = await source.getRepository(Session).find({ where: { old: true }, take: n }); await source.getRepository(Session).delete(rows.map((row) => row.id)); }
export async function f3(source, ctx, n) { const rows = await source.getRepository(ctx, Session).createQueryBuilder("s").where("s.old").take(n).getMany(); await source.getRepository(ctx, User).remove(rows); }
