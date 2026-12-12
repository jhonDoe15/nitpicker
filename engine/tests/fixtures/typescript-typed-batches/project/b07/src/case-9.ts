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
  await prisma.$transaction(async (tx) => {
    for (const id of ids) {
      const user = await tx.user.findUnique({ where: { id } });
      out.push(user);
    }
  });
}
