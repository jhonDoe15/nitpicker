import { log } from './src/logger';
jest.mock('./src/logger');
const { handle } = jest.requireActual('./src/handler');
it('handles', () => {
  handle(log);
});
