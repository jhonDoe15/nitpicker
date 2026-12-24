import { Kysely } from 'kysely';
import { z } from 'zod';
import { chunk } from 'lodash';
async function removePart(db: Kysely<Tables>, part: string[]) {
  await db.deleteFrom('customer').where('id', 'in', part).execute();
}
export async function remove(db: Kysely<Tables>, ids: string[], more: string[]) {
  for (const part of chunk(ids, 500)) await removePart(db, part);
  await removePart(db, more);
}
