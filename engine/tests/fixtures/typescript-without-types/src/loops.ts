import axios from 'axios';
import { Client } from 'pg';
import { send } from './mailer';

declare const userRepository: any, orderRepo: any, ids: string[], db: any;

export async function perItem() {
  for (const id of ids) await userRepository.findOne({ where: { id } });
  for (const id of ids) await axios.get(`/users/${id}`);
  for (const id of ids) await send(id);
  for (const id of ids) {
    const order = orderRepo.create({ id });
    await orderRepo.save(order);
  }
  for (const id of ids) {
    const query = orderRepo.create({ id });
    await query;
  }
  await userRepository.find({ where: { id: ids } });
  ids.forEach((id) => db.query('select * from users where id = $1', [id]));
  for (const id of ids) await new Client().query(id);
}

export async function nightlyJob() {
  for (const id of ids) {
    await db.update({ id });
    await axios.post('/notify', { id });
  }
}

export function lists(items: string[], target: string[], pages: any) {
  target.push(...items);
  target.push(...['a', 'b']);
  let all = [];
  for (const page of pages) all = all.concat(page.items);
  let text = '';
  for (const page of pages) text = text.concat(page.text);
  return items.reduce((found, item) => found.concat([item]), []);
}
