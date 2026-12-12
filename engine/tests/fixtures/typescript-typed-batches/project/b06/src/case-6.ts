import { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
export async function run(id: number, key: string) { const user = prisma.user; await user.findUnique({ where: { id } }); }