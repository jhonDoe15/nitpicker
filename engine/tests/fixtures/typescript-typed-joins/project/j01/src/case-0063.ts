import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findOne({ include: [{ model: Line }, 'refunds'] });
}
