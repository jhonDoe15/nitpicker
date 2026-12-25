import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../repeated-runs.mts';
import type { Comparison } from './comparison.mts';

const { DefinitionType } = TSESLint.Scope;

function isObject(
  node: TSESTree.Node | TSESTree.VariableDeclarator['init'] | undefined,
): node is TSESTree.ObjectExpression {
  return node?.type === AST_NODE_TYPES.ObjectExpression;
}

function assignedObjects(variable: TSESLint.Scope.Variable): TSESTree.ObjectExpression[] {
  return variable.references.flatMap(({ identifier }) => {
    const { parent } = identifier;
    const right =
      parent.type === AST_NODE_TYPES.AssignmentExpression && parent.left === identifier
        ? parent.right
        : undefined;
    return isObject(right) ? [right] : [];
  });
}

function propertiesOf(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.ObjectExpression[] {
  const value = unwrapped(node);
  if (isObject(value)) {
    return [value];
  }
  const variable =
    value.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, value) : undefined;
  const definition = variable?.defs[0];
  if (variable === undefined || definition?.type !== DefinitionType.Variable) {
    return [];
  }
  const { init } = definition.node;
  return isObject(init) ? [init] : assignedObjects(variable);
}

export function carries(
  sourceCode: SourceCode,
  added: TSESTree.Node,
  comparison: Comparison,
): boolean {
  const objects = propertiesOf(sourceCode, added);
  return (
    objects.length > 0 &&
    objects.every((object) =>
      comparison.keys.every((key, index) =>
        keeps(sourceCode, object, { key, compared: comparison.compared[index] }),
      ),
    )
  );
}

function namesKey(property: TSESTree.ObjectLiteralElement, key: string): boolean {
  return (
    property.type !== AST_NODE_TYPES.SpreadElement &&
    (property.computed ||
      property.key.type !== AST_NODE_TYPES.Identifier ||
      property.key.name === key)
  );
}

function spreadParts(value: TSESTree.Node, key: string): readonly TSESTree.Node[] | undefined {
  if (value.type === AST_NODE_TYPES.ConditionalExpression) {
    return [value.consequent, value.alternate];
  }
  if (value.type === AST_NODE_TYPES.LogicalExpression) {
    return [value.right];
  }
  if (!isObject(value) || value.properties.some((property) => namesKey(property, key))) {
    return undefined;
  }
  return value.properties.flatMap((property) =>
    property.type === AST_NODE_TYPES.SpreadElement ? [property.argument] : [],
  );
}

function mayHold(spread: TSESTree.Node, key: string): boolean {
  const queue = [spread];
  for (const current of queue) {
    const parts = spreadParts(unwrapped(current), key);
    if (parts === undefined) {
      return true;
    }
    for (const part of parts) {
      queue.push(part);
    }
  }
  return false;
}

function keeps(
  sourceCode: SourceCode,
  { properties }: TSESTree.ObjectExpression,
  { key, compared }: { key: string; compared: TSESTree.Node | undefined },
): boolean {
  const at = properties.findIndex(
    (property) =>
      property.type === AST_NODE_TYPES.Property &&
      property.key.type === AST_NODE_TYPES.Identifier &&
      property.key.name === key &&
      compared !== undefined &&
      sourceCode.getText(property.value) === sourceCode.getText(compared),
  );
  return (
    at !== -1 &&
    !properties
      .slice(at)
      .some(
        (property) =>
          property.type === AST_NODE_TYPES.SpreadElement && mayHold(property.argument, key),
      )
  );
}
