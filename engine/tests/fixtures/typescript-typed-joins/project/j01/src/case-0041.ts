import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
const qb = orders.createQueryBuilder('o');
{ qb.leftJoinAndSelect('o.items', 'i'); }
qb.leftJoinAndSelect('o.payments', 'p');
return qb.getMany();
}
