import { describe, expect, it } from 'vitest';
import { designFacts, designRun, fn, owner } from '../test-support/design-facts.mts';

type Reach = 'public' | 'packaged' | 'private';

const catalog = owner('src/shop/Catalog.java', 'Catalog');
const service = owner('src/shop/CatalogService.java', 'CatalogService', {
  fields: [{ name: 'catalog', private: true }],
});
const checkout = owner('src/shop/Checkout.java');
const params = [{ name: 'sku', type: 'String' }];
const FORWARDS =
  'CatalogService only forwards: each of its 3 non-private methods passes its parameters unchanged ' +
  'to Catalog (src/shop/Catalog.java) and returns the result, and other code already calls Catalog ' +
  'directly. Use Catalog where CatalogService is used, or give CatalogService something to own ' +
  '(a policy, a type change, a narrower surface). If this is intended, add ' +
  '{"rule":"pass-through-module","paths":["src/shop/CatalogService.java"],"reason":"..."} ' +
  'to "exceptions" in nitpicker.config.json.';

function reach(kind: Reach) {
  return { exported: kind === 'public', ...(kind === 'packaged' ? { packaged: true } : {}) };
}

function messages(members: readonly Reach[], targets: readonly Reach[]) {
  const held = targets.map((kind, index) =>
    fn(catalog, `step${String(index)}`, { params, returns: 'String', ...reach(kind) }),
  );
  const forwards = members.map((kind, index) => {
    const target = held[index]?.id ?? '';
    return fn(service, `step${String(index)}`, {
      params,
      returns: 'String',
      ...reach(kind),
      forward: { target, arguments: [0], returned: true },
      calls: [{ target, line: 3, receiver: 'this.catalog' }],
    });
  });
  const around = fn(checkout, 'buy', { calls: [{ target: held[0]?.id ?? '', line: 4 }] });
  const facts = designFacts({
    types: [catalog, service, checkout],
    callables: [...held, ...forwards, around],
  });
  return designRun(facts, 'pass-through-module').map(({ message }) => message);
}

describe('pass-through-module over members that only their package can call', () => {
  it('reports a class none of whose members is public', () => {
    const [message, ...others] = messages(
      ['packaged', 'packaged', 'packaged'],
      ['packaged', 'public', 'packaged'],
    );

    expect(others).toEqual([]);
    expect(message).toBe(FORWARDS);
  });

  it('counts public and package-private members together', () => {
    const found = messages(['public', 'packaged', 'packaged'], ['public', 'packaged', 'packaged']);

    expect(found).toEqual([FORWARDS]);
  });

  it.each<[string, readonly Reach[], readonly Reach[]]>([
    [
      'it opens a package-private method to other packages',
      ['public', 'packaged', 'packaged'],
      ['packaged', 'packaged', 'packaged'],
    ],
    [
      'a member is private',
      ['packaged', 'packaged', 'packaged', 'private'],
      ['packaged', 'packaged', 'packaged', 'packaged'],
    ],
    [
      'it calls what only the other class can call',
      ['packaged', 'packaged', 'packaged'],
      ['packaged', 'packaged', 'private'],
    ],
    ['it has two members', ['packaged', 'packaged'], ['packaged', 'packaged']],
  ])('passes when %s', (_reason, members, targets) => {
    expect(messages(members, targets)).toEqual([]);
  });
});
