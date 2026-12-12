import { createContainer } from 'awilix';
const c = createContainer();
import { asFunction, asClass, asValue } from 'awilix';
class Orders { constructor() { c.resolve('b'); } }
export const wire = { a: asFunction(() => c.resolve('b')).singleton(), b: asClass(class { constructor() { c.resolve('x'); } }), v: asValue(c.resolve('v')) };
export const own = asClass(Orders);