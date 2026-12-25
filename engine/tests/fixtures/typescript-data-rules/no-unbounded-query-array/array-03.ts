import { Kysely } from 'kysely';
import { z } from 'zod';
const Body = z.object({ ids: z.array(z.string()).max(100) });
export async function lookup(db: Kysely<Tables>, body: unknown) {
  const { ids } = Body.parse(body);
  return db.selectFrom('customer').selectAll().where('id', 'in', ids).execute();
}
