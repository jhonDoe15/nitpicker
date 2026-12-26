import { Kysely, sql } from "kysely"; export const f = (db: any, rows: string[] | undefined) => db.insertInto("asset").values(rows).execute();
