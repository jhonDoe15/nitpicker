import { Invoice, Line } from './entities';
export async function run() {
const inc = [{ association: 'lines' }, { association: 'refunds' }];
return Invoice.findAll({ include: inc });
}
