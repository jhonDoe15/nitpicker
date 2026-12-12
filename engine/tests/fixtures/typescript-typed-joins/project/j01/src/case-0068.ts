import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findByPk(1, { include: [{ association: Invoice.lines }, 'refunds'] } as never);
}
