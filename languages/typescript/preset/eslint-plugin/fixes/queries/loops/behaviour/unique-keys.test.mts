import { describe, expect, it } from 'vitest';
import { ormProject } from '../../../../test-support/projects/orm-project.mts';
import { hasUniqueKeys } from '../unique-keys.mts';
import { argumentOf, probed } from '../../../support/test-support/probe.mts';

const project = ormProject('unique-keys');

function unique(definition: string): boolean | undefined {
  const source = project.typed(
    `declare const set: Set<string>; declare const n: number; ${definition} use(ids);`,
  );
  const [found] = probed(
    { ...source, root: project.root },
    'CallExpression[callee.name="use"]',
    (node, context) => hasUniqueKeys(context, argumentOf(node, 0)),
  );
  return found;
}

describe('hasUniqueKeys', () => {
  it.each([
    'const ids = [...new Set(n)];',
    'const ids = [...set];',
    'const ids = [...set.keys()];',
    'const ids = Object.keys({ a: 1 });',
    'const ids = Array.from(new Map());',
    'const ids = Array.from(set);',
  ])('trusts %s', (definition) => {
    expect(unique(definition)).toStrictEqual(true);
  });

  it.each([
    'const ids = [...n];',
    'const ids = [...set, "a"];',
    'const ids = [...new Array(3)];',
    'const ids = Array.from(set, String);',
    'const ids = list();',
    'const ids = "a";',
    'let ids = [...set];',
  ])('does not trust %s', (definition) => {
    expect(unique(definition)).toStrictEqual(false);
  });

  it('does not trust an expression that is not a name', () => {
    expect(
      probed('use(a.b);', 'CallExpression', (node, context) =>
        hasUniqueKeys(context, argumentOf(node, 0)),
      ),
    ).toStrictEqual([false]);
  });
});
