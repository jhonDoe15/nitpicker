import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';
import {
  branchesOf,
  freshValue,
  plainExpression,
  returnedExpressions,
} from '../stores/fresh-values.mts';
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

function comparesItself(options: TSESTree.Node): boolean {
  const plain = plainExpression(options);
  return (
    plain.type !== AST_NODE_TYPES.ObjectExpression ||
    plain.properties.some(
      (property) =>
        property.type !== AST_NODE_TYPES.Property || keyName(property) === 'areStatePropsEqual',
    )
  );
}

function keepsStateProps([, , merge, options]: readonly TSESTree.CallExpressionArgument[]): boolean {
  const merged = merge !== undefined && !isNothing(merge);
  return merged || (options !== undefined && !isNothing(options) && comparesItself(options));
}

function ownConstant(
  { sourceCode }: Source,
  node: TSESTree.Node,
  owner: FunctionNode,
): TSESTree.Node {
  if (node.type !== AST_NODE_TYPES.Identifier) {
    return node;
  }
  const variable = variableNamed(sourceCode, node);
  const [definition, ...others] = variable?.defs ?? [];
  const isOwnConstant =
    others.length === 0 &&
    variable?.scope.variableScope.block === owner &&
    definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier;
  return isOwnConstant ? (definition.node.init ?? node) : node;
}

function freshProperty(
  source: Source,
  property: TSESTree.ObjectLiteralElement,
  owner: FunctionNode,
): ConnectedProp[] {
  if (property.type !== AST_NODE_TYPES.Property || property.kind !== 'init' || property.method) {
    return [];
  }
  const prop = keyName(property);
  const value = ownConstant(source, property.value, owner);
  const what = branchesOf(value)
    .map((branch) => freshValue(branch))
    .find((described) => described !== undefined);
  return prop === undefined || what === undefined ? [] : [{ value, prop, what }];
}

function pickedProps(source: Source, picker: FunctionNode, isFactory: boolean): ConnectedProp[] {
  return returnedExpressions(picker)
    .flatMap((returned) => branchesOf(returned))
    .flatMap((branch) => {
      const made = isFactory ? functionOf(source.sourceCode, branch) : undefined;
      if (made !== undefined) {
        return pickedProps(source, made, false);
      }
      const object = ownConstant(source, branch, picker);
      return object.type === AST_NODE_TYPES.ObjectExpression
        ? object.properties.flatMap((property) => freshProperty(source, property, picker))
        : [];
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
