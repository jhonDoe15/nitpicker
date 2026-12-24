import { beforeAll, describe, expect, it } from 'vitest';
import { alignUnits, writtenNames } from '../../extract/lockstep.mts';
import { pairOf, required } from '../../extract/syntax.mts';
import { boundNames } from '../../tree/names.mts';
import { present } from '../../tree/nodes.mts';
import { javaTree, methodsIn, type JavaTree } from './test-support/java-tree.mts';

const trees: JavaTree[] = [];

beforeAll(async () => {
  trees.push(await javaTree());
});

function aligned(first: string, second: string, parameters = ''): unknown {
  const root = present(trees[0])(
    `class A { void a(${parameters}) { ${first} } void b(${parameters}) { ${second} } }`,
  );
  const methods = pairOf(methodsIn(root));
  const result = alignUnits(
    methods,
    [[required(methods[0], 'body'), required(methods[1], 'body')]],
    {
      locals: methods.map(boundNames),
      written: methods.map(writtenNames),
      wide: false,
    },
  );
  return result.declined === undefined
    ? result.holes
        .filter((hole) => hole.kind !== 'type')
        .map(({ type, kind, occurrences }) => [
          kind,
          type,
          ...occurrences.flatMap(({ a, b }) => [a.text, b.text]),
        ])
    : result.declined;
}

const PLAIN = 'the copies differ in code that is not a plain value';

const DIRECT = 'direct';
describe('walking two Java copies in lockstep', () => {
  it.each([
    ['a number', 'use(1);', 'use(2);', '', [[DIRECT, 'int', '1', '2']]],
    ['a parameter and a literal', 'use(x);', 'use(5);', 'int x', [[DIRECT, 'int', 'x', '5']]],
    [
      'a parameter declared with trailing dimensions and a literal',
      'use(x);',
      'use(5);',
      'int x[]',
      'the differing values have different types',
    ],
    ['a char that stays a char', "use('a');", "use('b');", '', [[DIRECT, 'char', "'a'", "'b'"]]],
    ['a char that narrows into a byte', "byte v = 'a';", "byte v = 'b';", '', PLAIN],
    ['a char that narrows into a short sum', "short v = 1 + 'a';", "short v = 1 + 'b';", '', PLAIN],
    ['a char in a returned value', "return (char) 0 + 'a';", "return (char) 0 + 'b';", '', PLAIN],
    [
      'values of different types',
      'use(1);',
      'use("x");',
      '',
      'the differing values have different types',
    ],
    ['a parameter that is written', 'x = 1; use(x);', 'x = 1; use(5);', 'int x', PLAIN],
    [
      'differently named members',
      'box.open();',
      'box.shut();',
      '',
      'the copies call or read differently named members',
    ],
    [
      'a local against an outer value',
      'int n = 1; use(n);',
      'int n = 1; use(m);',
      '',
      'one copy names a local where the other names an outer value',
    ],
    [
      'an inconsistent rename',
      'int n = 1; int m = 2; use(n); use(n);',
      'int p = 1; int q = 2; use(p); use(q);',
      '',
      'the copies rename a local inconsistently',
    ],
    ['different declared types', 'int n = 1;', 'long n = 1;', '', 'the copies use different types'],
  ])('judges %s', (_name, first, second, parameters, expected) => {
    expect(aligned(first, second, parameters)).toEqual(expected);
  });
});
