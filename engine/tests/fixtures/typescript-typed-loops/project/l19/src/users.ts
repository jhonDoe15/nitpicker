import type { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
export async function loadUser(id: string) {
  return prisma.user.findUnique({ where: { id } });
}
export async function toKey(id: string) {
  return `user:${id}`;
}
