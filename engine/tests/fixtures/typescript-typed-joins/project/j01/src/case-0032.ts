import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findAll({ include: [{ model: Line, as: 'lines' }, { association: 'refunds' }] });
}
