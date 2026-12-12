import { container } from 'tsyringe';
export const x = [(0, container.resolve)('a'), container!.resolve('b'), (container.resolve)('c')];