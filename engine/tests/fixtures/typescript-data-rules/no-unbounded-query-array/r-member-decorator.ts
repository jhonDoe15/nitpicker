import { Kysely } from 'kysely';
export class Repo {
  @Batch.chunked()
  async remove(ids) {
    await this.db.deleteFrom('a').where('id', 'in', ids).execute();
  }
  @Batch.traced()
  async drop(ids) {
    await this.db.deleteFrom('a').where('id', 'in', ids).execute();
  }
}
