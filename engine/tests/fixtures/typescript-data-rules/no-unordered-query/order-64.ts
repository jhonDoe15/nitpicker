import { Kysely } from 'kysely';
export async function f1(db: Kysely<any>, n) { return db.selectFrom(db.selectFrom("job").select("id").where("on", "=", true).limit(100).as("some")).select((eb) => eb.fn.countAll<number>().as("n")).executeTakeFirstOrThrow(); }
