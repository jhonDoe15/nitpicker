import { container, instanceCachingFactory, predicateAwareClassFactory } from 'tsyringe';
const useFactory = (c: typeof container) => c.resolve('b');
export const wire = () => container.register('a', { useFactory });