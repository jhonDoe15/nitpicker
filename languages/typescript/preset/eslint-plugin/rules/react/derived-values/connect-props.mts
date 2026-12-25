import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';
import { plainExpression, returnedExpressions } from '../stores/fresh-values.mts';
import { freshStored, isEmptyLiteral } from './fallbacks.mts';
import { functionOf } from './named-functions.mts';

export type ConnectedProp = {
  readonly value: TSESTree.Node;
  readonly prop: string;
  readonly what: string;
};

type Source = { readonly sourceCode: SourceCode };

function isReduxConnect(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definition = variableNamed(sourceCode, callee)?.defs.at(0);
  return (
    definition?.type === TSESLint.Scope.DefinitionType.ImportBinding &&
    definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
    definition.parent.source.value === 'react-redux' &&
    definition.node.type === AST_NODE_TYPES.ImportSpecifier &&
    nameOf(definition.node.imported) === 'connect'
  );
}

function isNothing(node: TSESTree.Node): boolean {
  const plain = plainExpression(node);
  return (
    (plain.type === AST_NODE_TYPES.Literal && plain.value === null) ||
    (plain.type === AST_NODE_TYPES.Identifier && plain.name === 'undefined')
  );
}

function keyName(property: TSESTree.Property): string | undefined {
  if (property.computed) {
    return undefined;
  }
  if (property.key.type === AST_NODE_TYPES.Identifier) {
    return property.key.name;
  }
  return property.key.type === AST_NODE_TYPES.Literal && typeof property.key.value === 'string'
    ? property.key.value
    : undefined;
}

function isOff(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Literal && node.value === false;
}

function comparesItself(options: TSESTree.Node): boolean {
  const plain = plainExpression(options);
  return (
    plain.type !== AST_NODE_TYPES.ObjectExpression ||
    plain.properties.some(
      (property) =>
        property.type !== AST_NODE_TYPES.Property ||
        keyName(property) === 'areStatePropsEqual' ||
        (keyName(property) === 'pure' && isOff(property.value)),
    )
  );
}

function keepsStateProps([
  ,
  ,
  merge,
  options,
]: readonly TSESTree.CallExpressionArgument[]): boolean {
  const merged = merge !== undefined && !isNothing(merge);
  return merged || (options !== undefined && !isNothing(options) && comparesItself(options));
}

function isConstOf(variable: TSESLint.Scope.Variable, owner: FunctionNode): boolean {
  const [definition, ...others] = variable.defs;
  return (
    others.length === 0 &&
    variable.scope.variableScope.block === owner &&
    definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const'
  );
}

function ownConstant(
  { sourceCode }: Source,
  node: TSESTree.Node,
  owner: FunctionNode,
): TSESTree.Node {
  const variable =
    node.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, node) : undefined;
  if (variable === undefined || !isConstOf(variable, owner)) {
    return node;
  }
  const declarator = variable.defs[0]?.node as TSESTree.VariableDeclarator;
  return declarator.id.type === AST_NODE_TYPES.Identifier ? (declarator.init ?? node) : node;
}

function freshProperty(
  source: Source,
  property: TSESTree.ObjectLiteralElement,
  owner: FunctionNode,
  guarded: boolean,
): ConnectedProp[] {
  if (property.type !== AST_NODE_TYPES.Property || property.kind !== 'init' || property.method) {
    return [];
  }
  const prop = keyName(property);
  const value = ownConstant(source, property.value, owner);
  const what = guarded && isEmptyLiteral(value) ? undefined : freshStored(source.sourceCode, value);
  return prop === undefined || what === undefined ? [] : [{ value, prop, what }];
}

function sidesOf(node: TSESTree.Node): TSESTree.Node[] {
  const plain = plainExpression(node);
  if (plain.type === AST_NODE_TYPES.ConditionalExpression) {
    return [...sidesOf(plain.consequent), ...sidesOf(plain.alternate)];
  }
  return plain.type === AST_NODE_TYPES.LogicalExpression
    ? [...sidesOf(plain.left), ...sidesOf(plain.right)]
    : [plain];
}

function pickedProps(source: Source, picker: FunctionNode, isFactory: boolean): ConnectedProp[] {
  const returned = returnedExpressions(picker);
  return returned.flatMap((expression) => {
    const sides = sidesOf(expression);
    const guarded = returned.length > 1 || sides.length > 1;
    return sides.flatMap((side) => {
      const made = isFactory ? functionOf(source.sourceCode, side) : undefined;
      if (made !== undefined) {
        return pickedProps(source, made, false);
      }
      const object = ownConstant(source, side, picker);
      return object.type === AST_NODE_TYPES.ObjectExpression
        ? object.properties.flatMap((property) => freshProperty(source, property, picker, guarded))
        : [];
    });
  });
}

export function connectedProps(source: Source, call: TSESTree.CallExpression): ConnectedProp[] {
  const [mapState] = call.arguments;
  if (
    mapState === undefined ||
    !isReduxConnect(source.sourceCode, call.callee) ||
    keepsStateProps(call.arguments)
  ) {
    return [];
  }
  const picker = functionOf(source.sourceCode, mapState);
  return picker === undefined ? [] : pickedProps(source, picker, true);
}
