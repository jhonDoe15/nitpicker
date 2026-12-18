import { type Order } from './src/order';
import { run } from './src/worker';
import { vi } from 'vitest';
vi.mock('./src/worker');
