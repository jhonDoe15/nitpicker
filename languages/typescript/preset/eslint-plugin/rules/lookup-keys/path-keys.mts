import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  referencesOf,
  resolveConstant,
  soleDefinition,
  stringValue,
  type SourceContext,
} from '../analysis/constant-resolution.mts';
import { functionBinding, nameOf, nodeChildren } from '../typed/node-views.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import { onlySpread } from '../typed/syntax-views.mts';

type Node = TSESTree.Node;
type Variable = TSESLint.Scope.Variable;
type Extension = { readonly delimiter: string; readonly property: string };

const { DefinitionType } = TSESLint.Scope;
const KEY_VIEWS: ReadonlySet<string | undefined> = new Set(['entries', 'keys']);
const EXTENSION_TEXTS = 3;

function plainMember(node: Node | undefined): TSESTree.MemberExpression | undefined {
  return node?.type === AST_NODE_TYPES.MemberExpression && !node.computed ? node : undefined;
}

function textOfPart(part: Node | undefined): Node | undefined {
  return part?.type === AST_NODE_TYPES.CallExpression && nameOf(part.callee) === 'String'
    ? part.arguments[0]
    : part;
}

function extensionOf(value: Node): Extension | undefined {
  if (value.type !== AST_NODE_TYPES.TemplateLiteral || value.quasis.length !== EXTENSION_TEXTS) {
    return undefined;
  }
  const [before, delimiter, after] = value.quasis.map((quasi) => quasi.value.cooked);
  const property = nameOf(plainMember(textOfPart(value.expressions[0]))?.property);
  return before === '' && after === '' && typeof delimiter === 'string' && property !== undefined
    ? { delimiter, property }
    : undefined;
}

function isKeptAs(context: SourceContext, key: Node, property: string): boolean {
  if (key.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  return referencesOf(context, key, key.name).some(({ identifier }) => {
    const { parent } = identifier;
    return (
      parent.type === AST_NODE_TYPES.Property &&
      parent.parent.type === AST_NODE_TYPES.ObjectExpression &&
      !parent.computed &&
      parent.value === identifier &&
      nameOf(parent.key) === property
    );
  });
}

function declaredNameOf(binding: Node | undefined): Node | undefined {
  return binding?.type === AST_NODE_TYPES.ArrayPattern
    ? (binding.elements[0] ?? undefined)
    : binding;
}

function loopedOver({ id, parent }: TSESTree.VariableDeclarator, name: Node): Node | undefined {
  const loop = parent.parent;
  return loop.type === AST_NODE_TYPES.ForOfStatement &&
    loop.left === parent &&
    declaredNameOf(id) === name
    ? loop.right
    : undefined;
}

function calledBackBy(
  callback: TSESLint.Scope.Definitions.ParameterDefinition['node'],
  name: Node,
): Node | undefined {
  const { parent, params } = callback;
  const receiver =
    declaredNameOf(params[0]) === name &&
    parent.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === callback
      ? plainMember(parent.callee)?.object
      : undefined;
  return receiver?.type === AST_NODE_TYPES.Identifier ? undefined : receiver;
}

function iteratedBy(definition: TSESLint.Scope.Definition): Node | undefined {
  if (definition.type === DefinitionType.Variable) {
    return loopedOver(definition.node, definition.name);
  }
  return definition.type === DefinitionType.Parameter
    ? calledBackBy(definition.node, definition.name)
    : undefined;
}

function iteratedCollection(iterated: Node | undefined): Node | undefined {
  const spread =
    iterated?.type === AST_NODE_TYPES.ArrayExpression ? onlySpread(iterated) : undefined;
  const source = spread ?? iterated;
  const view =
    source?.type === AST_NODE_TYPES.CallExpression ? plainMember(source.callee) : undefined;
  return view !== undefined && KEY_VIEWS.has(nameOf(view.property)) ? view.object : source;
}

function givenVariables(context: SourceContext, variable: Variable): (Variable | undefined)[] {
  const definition = variable.defs[0];
  if (definition?.type !== DefinitionType.Parameter) {
    return [];
  }
  const { params } = definition.node;
  const index = params.findIndex((parameter) => parameter === definition.name);
  const name = functionBinding(definition.node);
  const uses = name === undefined ? [] : referencesOf(context, name, name.name);
  return uses.flatMap(({ identifier }) => {
    const call = identifier.parent;
    const given =
      call.type === AST_NODE_TYPES.CallExpression && call.callee === identifier
        ? call.arguments[index]
        : undefined;
    return given?.type === AST_NODE_TYPES.Identifier
      ? [findVariable(context, given, given.name)]
      : [];
  });
}

function isSameCollection(context: SourceContext, left: Node, right: Node | undefined): boolean {
  if (left.type !== AST_NODE_TYPES.Identifier || right?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const one = findVariable(context, left, left.name);
  const other = findVariable(context, right, right.name);
  if (one === undefined || other === undefined) {
    return false;
  }
  const given = new Set([one, ...givenVariables(context, one)]);
  return [other, ...givenVariables(context, other)].some(
    (variable) => variable !== undefined && given.has(variable),
  );
}

function isSplitKey(
  context: SourceContext,
  node: Node,
  { collection, delimiter }: { readonly collection: Node; readonly delimiter: string },
): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = plainMember(node.callee);
  if (
    callee?.object.type !== AST_NODE_TYPES.Identifier ||
    nameOf(callee.property) !== 'split' ||
    stringValue(node.arguments[0]) !== delimiter
  ) {
    return false;
  }
  const definition = soleDefinition(context, callee.object);
  return (
    definition !== undefined &&
    isSameCollection(context, collection, iteratedCollection(iteratedBy(definition)))
  );
}

export function isPathKey(context: SourceContext, collection: Node, key: Node): boolean {
  const extension = extensionOf(resolveConstant(context, key));
  return (
    extension !== undefined &&
    isKeptAs(context, key, extension.property) &&
    [...depthFirst<Node>(context.sourceCode.ast, nodeChildren)].some((node) =>
      isSplitKey(context, node, { collection, delimiter: extension.delimiter }),
    )
  );
}
