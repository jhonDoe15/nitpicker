import { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
declare const ids: number[];
declare const emails: string[];
declare const teamIds: string[];
declare const events: { ownerId: number; teamId: string }[];
declare const scope: number;
declare const out: unknown[];
declare function use(value: unknown): void;
export async function run() {
  const usersById = new Map<number, { id: number; email: string; name: string; teamId: number; }>();
  for (let index = 0; index < ids.length; index += 500) {
    const part = ids.slice(index, index + 500);
    for (const row of await prisma.user.findMany({ where: { id: { in: part } } })) {
      usersById.set(row.id, row);
    }
  }
  const rows = await Promise.all(
    ids.map(async (id) => {
      const user = usersById.get(id) ?? null;
      return user ?? null;
    }),
  );
  use(rows);
}
