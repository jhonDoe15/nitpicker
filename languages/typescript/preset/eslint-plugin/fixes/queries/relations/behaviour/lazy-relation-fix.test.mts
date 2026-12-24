import { describe, expect, it } from 'vitest';
import type { Relation } from '../../../../rules/effects/relations/typeorm-schema.mts';
import { isMemberCall } from '../../../../rules/events/emitter-creations.mts';
import { lazyRelationFix } from '../lazy-relation-fix.mts';
import { callOf, fixedBy } from '../../../support/test-support/probe.mts';

const TO_ONE: Relation = {
  entity: 'Order',
  relation: 'customer',
  shape: { many: false, eagerMany: false, siblings: new Map() },
};

function extended(code: string, relation: Relation = TO_ONE): string | undefined {
  return fixedBy(code, 'CallExpression[callee.property.name="find"]', (node, context) => {
    const call = callOf(node);
    return isMemberCall(call)
      ? lazyRelationFix(context, { call, method: 'find', label: 'find', options: 0 }, relation)
      : undefined;
  });
}

describe('lazyRelationFix', () => {
  it.each([
    ['repo.find();', "repo.find({ relations: ['customer'] });"],
    ['repo.find({});', "repo.find({ relations: ['customer'] });"],
    ['repo.find({ relations: [] });', "repo.find({ relations: ['customer'] });"],
    ['repo.find({ relations: ["a"] });', 'repo.find({ relations: ["a", "customer"] });'],
    [
      'repo.find({ relations: { a: true } });',
      'repo.find({ relations: { a: true, customer: true } });',
    ],
  ])('extends %s', (code, output) => {
    expect(extended(code)).toStrictEqual(output);
  });

  it.each([
    'repo.find(options);',
    'repo.find(...args);',
    'repo.find({}, extra);',
    'repo.find({ ...base });',
    "repo.find({ select: ['id'] });",
    'repo.find({ relations: names });',
    'repo.find({ relations: [name] });',
    "repo.find({ relations: ['a', , 'b'] });",
    'repo.find({ relations: [/* none */] });',
  ])('declines %s', (code) => {
    expect(extended(code)).toBeUndefined();
  });

  it.each([
    ['its shape is unknown', { entity: 'Order', relation: 'customer' }],
    ['its name is not an identifier', { ...TO_ONE, relation: 'a.b' }],
    [
      'the entity already loads a collection eagerly',
      { ...TO_ONE, shape: { many: true, eagerMany: true, siblings: new Map() } },
    ],
  ])('declines when %s', (_name, relation) => {
    expect(extended('repo.find({});', relation)).toBeUndefined();
  });

  it('declines to create options for a relation whose shape is unknown', () => {
    expect(extended('repo.find();', { entity: 'Order', relation: 'customer' })).toBeUndefined();
  });
});
