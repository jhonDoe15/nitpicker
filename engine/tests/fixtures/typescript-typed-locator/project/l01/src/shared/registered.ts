import { container } from 'tsyringe';
import { Container } from 'inversify';
import { asClass, asFunction, createContainer } from 'awilix';
const c = createContainer();
export function namedFactory() { return container.resolve('named'); }
export const arrowFactory = () => container.resolve('arrow');
export class Registered { constructor() { container.resolve('class'); } run() { return container.resolve('method'); } }
export const registry = { build: () => container.resolve('build'), make() { return container.resolve('make'); } };
export function conditional() { return container.resolve('conditional'); }
export function fallback() { return container.resolve('fallback'); }
export function wrappedTwice() { return container.resolve('twice'); }
export function unregistered() { return container.resolve('unregistered'); }
const once = <T>(fn: T) => fn;
export const wire = (flag: boolean, inv: Container) => [
  asFunction(namedFactory),
  asFunction(arrowFactory),
  asClass(Registered),
  asFunction(registry.build),
  asFunction(flag ? conditional : fallback),
  asFunction(once(once(wrappedTwice))),
  inv.bind('x').toDynamicValue(flag ? () => inv.get('a') : (() => inv.get('b'))),
  inv.bind('y').toDynamicValue((0, () => inv.get('c'))),
  inv.bind('z').toDynamicValue((() => inv.get('d')) ?? (() => inv.get('e'))),
  inv.bind('w').toDynamicValue((() => inv.get('f')) && (() => inv.get('g'))),
  c.resolve('outside'),
];
export const providers = [
  { provide: 'a', useFactory: () => container.resolve('p1') },
  { provide: 'b', 'useFactory': () => container.resolve('p2') },
  { provide: 'c', ['useFactory']: () => container.resolve('p3') },
  { provide: 'd', useFactory() { return container.resolve('p4'); } },
  { provide: 'e', useFactory: namedFactory },
  { provide: 'f', factory: () => container.resolve('p6') },
  { provide: 'g', useFactory: flagged() ? () => container.resolve('p7') : undefined },
];
function flagged() { return container.resolve<boolean>('flag'); }
