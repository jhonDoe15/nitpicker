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
  if (scope > 0) {
    ids.forEach(async (id) => {
      const user = await prisma.user.findUnique({ where: { id } });
      console.log(user?.email);
    });
  }
}
