import { EntityManager, Repository } from 'typeorm';
import { Customer, Item, Order } from './entities';
declare const orders: Repository<Order>;
declare const items: Repository<Item>;
declare const manager: EntityManager;
export async function run() {
const qb = orders.createQueryBuilder('o');
const withItems = await qb.clone().leftJoinAndSelect('o.items', 'i').getMany();
const withPayments = await qb.clone().leftJoinAndSelect('o.payments', 'p').getMany();
return [withItems, withPayments];
}
