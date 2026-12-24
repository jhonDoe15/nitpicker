import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../rules/typed/node-views.mts';
import { hasCommentIn, inserting, replacing, type FixPlan } from './ranges.mts';

const SPACES_END = /[^ \t]|$/u;

export function keyName(property: TSESTree.ObjectLiteralElement): string | undefined {
  if (property.type !== AST_NODE_TYPES.Property || property.computed) {
    return undefined;
  }
  return property.key.type === AST_NODE_TYPES.Identifier
    ? property.key.name
    : String(property.key.value);
}

export function valueOf(
  options: TSESTree.ObjectExpression,
  key: string,
): TSESTree.Node | undefined {
  const property = options.properties.find((each) => keyName(each) === key);
  return property?.type === AST_NODE_TYPES.Property ? property.value : undefined;
}

export function isPlainObject(
  node: TSESTree.Node | undefined,
  { allowSpread }: Readonly<Record<string, unknown>> = {},
): node is TSESTree.ObjectExpression {
  return (
    node?.type === AST_NODE_TYPES.ObjectExpression &&
    node.properties.every((property) =>
      property.type === AST_NODE_TYPES.SpreadElement
        ? allowSpread === true
        : !property.computed && property.kind === 'init',
    )
  );
}

export function addingProperty(
  sourceCode: SourceCode,
  object: TSESTree.ObjectExpression,
  text: string,
): FixPlan | undefined {
  const last = object.properties.at(-1);
  if (last !== undefined) {
    return inserting(last.range[1], `, ${text}`);
  }
  return hasCommentIn(sourceCode, object.range)
    ? undefined
    : replacing(object.range, `{ ${text} }`);
}

function removedRange(
  sourceCode: SourceCode,
  property: TSESTree.ObjectLiteralElement,
): TSESTree.Range {
  const next = sourceCode.getTokenAfter(property);
  const previous = sourceCode.getTokenBefore(property);
  if (next?.value === ',') {
    const spaces = sourceCode.text.slice(next.range[1]).search(SPACES_END);
    return [property.range[0], next.range[1] + spaces];
  }
  const [start, end] = property.parent.range;
  return previous?.value === ',' ? [previous.range[0], property.range[1]] : [start + 1, end - 1];
}

export function removingProperty(
  sourceCode: SourceCode,
  property: TSESTree.ObjectLiteralElement,
): FixPlan | undefined {
  const range = removedRange(sourceCode, property);
  return hasCommentIn(sourceCode, range) ? undefined : replacing(range, '');
}
