import { Kysely } from "kysely"; export const f = (db: Kysely) => db.with("a").limit(10);
