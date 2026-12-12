import { container } from 'tsyringe';
export const wire = () => container.register('a', { useFactory: (c) => c.resolve('b') });