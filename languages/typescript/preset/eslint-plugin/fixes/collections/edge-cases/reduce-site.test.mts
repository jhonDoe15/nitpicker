import { expect, it } from 'vitest';
import { isCallback } from '../../../rules/typed/syntax-views.mts';
import { probed } from '../../test-support/probe-calls.mts';
import { reduceSite } from '../reduce/reduce-site.mts';

it.each([
  'const add = (all, item) => all.concat(item);',
  'use(1, (all, item) => all.concat(item));',
])('finds no reduce call around the callback in %s', (code) => {
  const found = probed({ code, selector: 'ArrowFunctionExpression' }, (context, node) =>
    isCallback(node) ? reduceSite(context, node, 'array') : 'no callback',
  );
  expect(found).toStrictEqual([undefined]);
});
