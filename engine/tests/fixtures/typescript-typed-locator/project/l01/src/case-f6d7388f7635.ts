import { container, instanceCachingFactory, predicateAwareClassFactory } from 'tsyringe';
class A {}
class B {}
export const wire = () => container.register('a', { useFactory: predicateAwareClassFactory((c) => c.resolve('flag') !== undefined, A, B) });