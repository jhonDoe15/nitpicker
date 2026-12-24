import { describe, expect, it } from 'vitest';
import { JSON_NULL } from '../analysis/typed/json-null.mts';
import type { AliasEntry, PythonModule } from '../analysis/typed/python-graph-types.mts';
import { aliases } from './import-aliases.mts';

const moduleNamed = (module: string, isPackage = false): PythonModule => ({
  file: `${module.replaceAll('.', '/')}.py`,
  module,
  isPackage,
});
const CART = moduleNamed('shop.orders.cart');

describe('the names an import binds', () => {
  it.each<[string, AliasEntry, PythonModule, [string, string]]>([
    ['import a.b', { module: 'os.path' }, CART, ['os', 'os']],
    ['import a.b as c', { module: 'os.path', asname: 'p' }, CART, ['p', 'os.path']],
    ['import a.b with a null alias', { module: 'os.path', asname: JSON_NULL }, CART, ['os', 'os']],
    ['an entry with neither name nor module', { module: JSON_NULL }, CART, ['', '']],
    ['from a import b', { module: 'os', name: 'sep' }, CART, ['sep', 'os.sep']],
    [
      'from a import b as c',
      { level: 0, module: 'os', name: 'sep', asname: 's' },
      CART,
      ['s', 'os.sep'],
    ],
    [
      'from . import b',
      { level: 1, module: JSON_NULL, name: 'lines' },
      CART,
      ['lines', 'shop.orders.lines'],
    ],
    [
      'from ..c import b',
      { level: 2, module: 'users', name: 'User' },
      CART,
      ['User', 'shop.users.User'],
    ],
    [
      'from . import b in a package',
      { level: 1, module: JSON_NULL, name: 'cart' },
      moduleNamed('shop.orders', true),
      ['cart', 'shop.orders.cart'],
    ],
    [
      'from . import b in a top-level module',
      { level: 1, module: JSON_NULL, name: 'helpers' },
      moduleNamed('script'),
      ['helpers', 'helpers'],
    ],
    [
      'a relative import above the top package',
      { level: 5, module: JSON_NULL, name: 'far' },
      CART,
      ['far', 'far'],
    ],
  ])('binds %s', (_, entry, importer, expected) => {
    expect([...aliases([entry], importer)]).toEqual([expected]);
  });
});
