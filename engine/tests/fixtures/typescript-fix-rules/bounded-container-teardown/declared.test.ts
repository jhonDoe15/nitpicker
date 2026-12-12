import { teardownContainer } from './containers';
import type { StartedPostgreSqlContainer } from './types';

let database: StartedPostgreSqlContainer;
let redisContainer: { stop(): Promise<void> };
const fixtures = { agent: { stop: async () => undefined } };

afterAll(async () => {
  await database.stop();
  await redisContainer.stop();
  await fixtures.agent.stop();
  await redisContainer?.stop();
  await redisContainer.stop?.();
  await (redisContainer).stop();
  await redisContainer.stop({ timeout: 0 });
  await redisContainer.stop(/* now */);
});

afterEach(function () {
  return redisContainer.stop();
});
