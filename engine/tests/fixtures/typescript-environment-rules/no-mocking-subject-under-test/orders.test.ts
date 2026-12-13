import { place } from './src/orders';
import { log } from './src/logger';
import { Cart } from './cart/index';
vi.mock('./src/orders');
vi.mock('./src/logger', () => ({ log: vi.fn() }));
vi.mock('./cart/index');
it('places', () => {
  place();
});
