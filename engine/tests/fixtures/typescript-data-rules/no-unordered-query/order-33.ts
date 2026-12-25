import { PrismaClient } from '@prisma/client';
export const first = (db: PrismaClient) => db.job.findMany({ take: 1 });
