import { container, instanceCachingFactory, predicateAwareClassFactory } from 'tsyringe';
const build = (c: typeof container) => c.resolve('b');
export const wire = () => container.register('a', { useFactory: build });