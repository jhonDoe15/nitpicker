import { log } from './src/logger';
vi.mock('./src/logger');
it('handles', async () => {
  const { handle } = await import('./src/handler');
  handle(log);
});
