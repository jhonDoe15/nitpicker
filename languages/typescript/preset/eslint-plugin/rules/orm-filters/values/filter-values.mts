import type TypeScript from 'typescript';
import { enclosingFunction } from '../../record-scope/ownership-checks.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import type { ProgramScope } from '../../program-rules/typed-program-rule.mts';
import { descendantsOf, ts } from '../../typed/typescript-views.mts';
import { keyOf } from '../filter-sites.mts';
import { declarationOf, unwrapped } from './value-paths.mts';

export type FilterValue = {
  readonly key: string;
  readonly value: TypeScript.Expression;
  readonly bound?: string | undefined;
};

export type Filter = { readonly values: readonly FilterValue[]; readonly whole: boolean };

const SKIPPED = new Set(['NOT', 'OR', 'not', 'isNot', 'none', 'notIn']);
const MODE = 'mode';
const AND = 'AND';
const OPERATORS = new Set([
  'AND',
  'contains',
  'endsWith',
  'equals',
  'every',
  'gt',
  'gte',
  'has',
  'hasEvery',
  'hasSome',
  'in',
  'is',
  'lt',
  'lte',
  'search',
  'some',
  'startsWith',
]);

type Condition = { readonly key: string; readonly written: TypeScript.Expression };

function writtenIn(property: TypeScript.ObjectLiteralElementLike): Condition | undefined {
  const assigned = ts.isPropertyAssignment(property);
  if (!(assigned || ts.isShorthandPropertyAssignment(property))) {
    return undefined;
  }
  const key = keyOf(property.name);
  return key === undefined || SKIPPED.has(key)
    ? undefined
    : { key, written: assigned ? property.initializer : property.name };
}

function conditionsIn({ key, written }: Condition, outer: string): Condition[] {
  if (key === MODE) {
    return [];
  }
  if (key === AND && ts.isArrayLiteralExpression(written)) {
    return written.elements.map((element) => ({ key: outer, written: element }));
  }
  return [{ key: OPERATORS.has(key) && outer !== '' ? outer : key, written }];
}

function valuesUnder(first: Condition): Filter {
  const pending = [first];
  const values: FilterValue[] = [];
  let whole = true;
  for (const { key, written } of pending) {
    const value = unwrapped(written);
    if (!ts.isObjectLiteralExpression(value)) {
      values.push({ key, value });
      continue;
    }
    const found = value.properties.map(writtenIn);
    whole = whole && !found.includes(undefined);
    const read = found.filter((one) => one !== undefined);
    appendAll(
      pending,
      read.flatMap((one) => conditionsIn(one, key)),
    );
  }
  return { values, whole };
}

function merged(parts: readonly Filter[]): Filter {
  return {
    values: parts.flatMap(({ values }) => values),
    whole: parts.every(({ whole }) => whole),
  };
}

type Local = {
  readonly declaration: TypeScript.VariableDeclaration;
  readonly object: TypeScript.ObjectLiteralExpression;
};

function localObject(name: TypeScript.Identifier, scope: ProgramScope): Local | undefined {
  const declaration = declarationOf(name, scope);
  if (
    declaration === undefined ||
    !ts.isVariableDeclaration(declaration) ||
    declaration.initializer === undefined
  ) {
    return undefined;
  }
  const object = unwrapped(declaration.initializer);
  return ts.isObjectLiteralExpression(object) ? { declaration, object } : undefined;
}

function writesTo(
  target: TypeScript.VariableDeclaration,
  { name, scope }: { readonly name: TypeScript.Identifier; readonly scope: ProgramScope },
): Filter {
  const owner = enclosingFunction(name);
  if (owner === undefined || enclosingFunction(target) !== owner) {
    return { values: [], whole: false };
  }
  const parts = descendantsOf(owner).flatMap((node) => {
    if (
      !ts.isBinaryExpression(node) ||
      node.operatorToken.kind !== ts.SyntaxKind.EqualsToken ||
      node.end > name.pos
    ) {
      return [];
    }
    const { left, right } = node;
    const written =
      ts.isPropertyAccessExpression(left) &&
      ts.isIdentifier(left.expression) &&
      scope.checker.getSymbolAtLocation(left.expression)?.valueDeclaration === target;
    return written && !SKIPPED.has(left.name.text)
      ? [valuesUnder({ key: left.name.text, written: right })]
      : [];
  });
  return { ...merged(parts), whole: parts.length === 0 };
}

export function filterValues(written: TypeScript.Expression, scope: ProgramScope): Filter {
  const filter = unwrapped(written);
  if (ts.isObjectLiteralExpression(filter)) {
    return valuesUnder({ key: '', written: filter });
  }
  const local = ts.isIdentifier(filter) ? localObject(filter, scope) : undefined;
  if (local === undefined || !ts.isIdentifier(filter)) {
    return { values: [], whole: false };
  }
  const { values, whole } = merged([
    valuesUnder({ key: '', written: local.object }),
    writesTo(local.declaration, { name: filter, scope }),
  ]);
  return {
    values: values.map((value) => ({ ...value, bound: `${filter.text}.${value.key}` })),
    whole,
  };
}
