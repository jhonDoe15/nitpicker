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
  for (const id of teamIds) {
    const users = await prisma.user.findMany({ where: { team: { id } } });
    out.push(users.length);
  }
}
