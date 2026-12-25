import { Kysely } from 'kysely';
export async function isTaken(db: Kysely<Tables>, name: string) {
  const row = await db.selectFrom('user').select('id').where('name', '=', name).limit(1).executeTakeFirst();
  return row !== undefined;
}
