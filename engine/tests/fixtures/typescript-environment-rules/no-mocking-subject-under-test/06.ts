import { log } from './src/logger';
vi.mock('./src/logger');
it('handles', async () => {
  const { handle } = await vi.importActual('./src/handler');
  handle(log);
});
