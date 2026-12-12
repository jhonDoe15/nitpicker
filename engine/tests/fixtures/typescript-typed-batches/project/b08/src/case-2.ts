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
    const tags = await prisma.tag.findMany({
      where: { userId },
      orderBy: { name: 'asc' },
      select: { id: true, name: true, userId: true },
    });
    out.push(tags.map((tag) => tag.name));
  }
}
