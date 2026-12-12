import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findAll({ include: [{ association: 'lines', separate: true }, { association: 'refunds', separate: true }] });
}
