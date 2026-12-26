import { Repository } from 'typeorm';
import { PrismaClient } from '@prisma/client';
import { Order, Wrapper, Overriding } from './store';
declare const repo: Repository<Order>;
declare const wrapperRepo: Wrapper;
declare const overridingRepo: Overriding;
declare const prisma: PrismaClient;
declare const name: string;
export async function run() { return (await overridingRepo.find()).length; }
