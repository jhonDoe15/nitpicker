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
  for (const userId of ids) {
    const tags = await prisma.tag.findMany({ where: { userId } });
    out.push(tags.filter((tag) => tag.name === 'a'));
  }
}
