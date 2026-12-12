import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findAll({ include: [{ all: true }] });
}
