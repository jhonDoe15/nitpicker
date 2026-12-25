import { redis } from './redis.ts';
export async function report(tenant: string, month: string) {
  const key = `report:${month}`;
  const known = await redis.get(key);
  if (known !== null) return JSON.parse(known);
  const body = await load(tenant, month);
  await redis.set(key, JSON.stringify(body), 'EX', 3600);
  return body;
}
