import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { plainExpression, returnedExpressions } from '../module-values/fresh-values.mts';
import { freshStored, isEmptyLiteral } from './fallbacks.mts';
import { functionOf } from './named-functions.mts';
import { writtenKey, type FunctionNode } from '../../typed/syntax-views.mts';
import { leafItems } from '../../../../../../../shared/traversal.mts';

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
        writtenKey(property) === 'areStatePropsEqual' ||
        (writtenKey(property) === 'pure' && isOff(property.value)),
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

function ownDeclarator(
  variable: TSESLint.Scope.Variable,
  owner: FunctionNode,
): TSESTree.VariableDeclarator | undefined {
  const [definition, ...others] = variable.defs;
  return others.length === 0 &&
    variable.scope.variableScope.block === owner &&
    definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const'
    ? definition.node
    : undefined;
}

function ownConstant(
  { sourceCode }: Source,
  node: TSESTree.Node,
  owner: FunctionNode,
): TSESTree.Node {
  const variable =
    node.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, node) : undefined;
  const declarator = variable === undefined ? undefined : ownDeclarator(variable, owner);
  return declarator?.id.type === AST_NODE_TYPES.Identifier ? (declarator.init ?? node) : node;
}

type Picked = {
  readonly owner: FunctionNode;
  readonly side: TSESTree.Node;
  readonly guarded: boolean;
};

function freshProperty(
  source: Source,
  property: TSESTree.ObjectLiteralElement,
  { owner, guarded }: Picked,
): ConnectedProp[] {
  if (property.type !== AST_NODE_TYPES.Property || property.kind !== 'init' || property.method) {
    return [];
  }
  const prop = writtenKey(property);
  const value = ownConstant(source, property.value, owner);
  const what = guarded && isEmptyLiteral(value) ? undefined : freshStored(source.sourceCode, value);
  return prop === undefined || what === undefined ? [] : [{ value, prop, what }];
}

function alternativesOf(node: TSESTree.Node): TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return [plainExpression(node.consequent), plainExpression(node.alternate)];
  }
  return node.type === AST_NODE_TYPES.LogicalExpression
    ? [plainExpression(node.left), plainExpression(node.right)]
    : undefined;
}

function returnedSides(owner: FunctionNode): Picked[] {
  const returned = returnedExpressions(owner);
  return returned.flatMap((expression) => {
    const sides = leafItems(plainExpression(expression), alternativesOf);
    const guarded = returned.length > 1 || sides.length > 1;
    return sides.map((side) => ({ owner, side, guarded }));
  });
}

function propsOf(source: Source, picked: Picked): ConnectedProp[] {
  const object = ownConstant(source, picked.side, picked.owner);
  return object.type === AST_NODE_TYPES.ObjectExpression
    ? object.properties.flatMap((property) => freshProperty(source, property, picked))
    : [];
}

function pickedProps(source: Source, picker: FunctionNode): ConnectedProp[] {
  return returnedSides(picker).flatMap((picked) => {
    const made = functionOf(source.sourceCode, picked.side);
    return made === undefined
      ? propsOf(source, picked)
      : returnedSides(made).flatMap((inner) => propsOf(source, inner));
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
  return picker === undefined ? [] : pickedProps(source, picker);
}
