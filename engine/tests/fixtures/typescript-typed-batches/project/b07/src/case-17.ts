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
  await Promise.all(events.map(async (event) => {
    Object.assign(event, { ownerId: scope });
    const user = await prisma.user.findUnique({ where: { id: event.ownerId } });
    out.push(user);
  }));
}
