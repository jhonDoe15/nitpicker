import { Invoice, Line } from './entities';
export async function run() {
return Invoice.findByPk(1, { include: ['lines', { association: 'refunds', required: false }] });
}
