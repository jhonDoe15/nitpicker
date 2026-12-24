import type { Knex } from 'knex';
import type { PrismaClient } from '@prisma/client';
import type { Repository } from 'typeorm';
import { chunkArray, claimNext } from './store';
declare const db: Knex;
declare const prisma: PrismaClient;
declare const users: Repository<{ id: string }>;
declare const ids: string[];
declare const rows: { id: string }[];
declare const size: number;
declare const signal: AbortSignal;
declare function use(value: unknown): void;

type Row = { id: string; email: string };

export class ImportJob {
  constructor(private readonly database: Knex) {}

  async store(imported: Row[]): Promise<number> {
    const parts = chunkArray(imported, 1000);
    let stored = 0;
    await this.database.transaction(async (trx) => {
      for (const some of parts) {
        await trx('users').insert(some).onConflict('id').ignore();
        stored += some.length;
      }
      for (const row of imported) {
        await trx('emails').insert({ user: row.id, email: row.email }).onConflict('id').ignore();
      }
    });
    return stored;
  }

  async export(write: (rows: Row[]) => Promise<void>): Promise<void> {
    for (let page = 0; ; page += 1) {
      const found = await prisma.user.findMany({ skip: page * 1000, take: 1000 });
      if (found.length === 0) return;
      for (const row of found) {
        use(await prisma.order.findMany({ where: { userId: row.id } }));
      }
      await write(found as Row[]);
    }
  }
}
