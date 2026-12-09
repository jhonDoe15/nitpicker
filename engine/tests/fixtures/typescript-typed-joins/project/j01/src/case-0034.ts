import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findAndCountAll({ include: [{ association: 'lines', separate: false }, 'refunds'] });
}
