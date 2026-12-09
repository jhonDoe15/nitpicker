import { Repository } from 'typeorm';
import { Order } from './entities';
declare const orders: Repository<Order>;
declare const twice: Repository<Order[] | Promise<Order[]>>;
export async function run() {
return twice.findOne({ relations: ['items', 'payments'] });
}
