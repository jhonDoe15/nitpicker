import { describe, expect, it } from 'vitest';
import { layerPackages } from '../layer-packages.mts';

const violation = (className: string, detail: string) => ({
  rule: 'spring-layout',
  className,
  fileName: `${className}.java`,
  detail,
});

describe('layerPackages', () => {
  it('lists each class of a package once, with the first violation that named it', () => {
    const first = violation('shop.Orders', 'service');
    const layers = layerPackages(
      [first, violation('shop.Orders', 'service'), violation('shop.Carts', 'service')],
      () => 'src/Orders.java',
    );

    expect(layers).toEqual(
      new Map([
        [
          'service',
          { first, classes: ['Orders', 'Carts'], names: new Set(['shop.Orders', 'shop.Carts']) },
        ],
      ]),
    );
  });
});
