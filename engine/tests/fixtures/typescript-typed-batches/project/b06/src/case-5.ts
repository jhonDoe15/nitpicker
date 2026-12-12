import { PrismaClient } from '@prisma/client';
declare const prisma: PrismaClient;
export async function run(id: number, key: string) { await prisma.$transaction(async (tx) => { await tx.user.findUnique({ where: { id } }); }); }