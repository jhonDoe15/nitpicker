import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
const flag = Math.random() > 0.5;
const qb = orders.createQueryBuilder('o');
if (flag) { qb.leftJoinAndSelect('o.items', 'i'); } else { qb.leftJoinAndSelect('o.payments', 'p'); }
return qb.getMany();
}
