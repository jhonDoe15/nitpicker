import type { StartedPostgresContainer } from './harness';
let db: StartedPostgresContainer;
afterAll(async () => {
  await db.stop();
});
