import { EntityManager, Repository } from 'typeorm';
import { PrismaClient } from '@prisma/client';
import { Account, Order } from './store';
declare const orderRepo: Repository<Order>;
declare const manager: EntityManager;
declare const prisma: PrismaClient;
declare const ready: boolean;
declare const where: { status: string };
declare function use(value: unknown): void;
export async function run() { const found = await prisma.user.findUnique({ where: { id: "a" } }); if (!found) { use(1); } }