import { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
declare const ids: number[];
declare const rows: { name: string; ownerId: number; team: string }[];
declare const scope: number;
declare const clock: { now(): number };
declare const out: unknown[];
declare function toData(row: { name: string }): { name: string; userId: number };
export async function run() {
  for (const row of rows) {
    const created = await prisma.$transaction(async (tx) => tx.tag.create({ data: { name: row.name, userId: 1 } }));
    out.push(created);
  }
}
