import { log } from './src/logger';
vi.mock('./src/logger');
const { handle } = require('./src/handler');
it('handles', () => {
  handle(log);
});
