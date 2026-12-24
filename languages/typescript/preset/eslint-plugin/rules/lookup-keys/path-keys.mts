import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../analysis/constant-resolution.mts';
import { depthFirst, nameOf, nodeChildren } from '../typed/node-views.mts';

type Node = TSESTree.Node;
type Variable = TSESLint.Scope.Variable;
type Extension = { readonly delimiter: string; readonly property: string };

const { DefinitionType } = TSESLint.Scope;
const KEY_VIEWS = new Set(['entries', 'keys']);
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
  const references = findVariable(context, key, key.name)?.references ?? [];
  return references.some(({ identifier }) => {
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

function iteratedBy(definition: TSESLint.Scope.Definition): Node | undefined {
  if (definition.type === DefinitionType.Variable) {
    const loop = definition.parent.parent;
    return loop.type === AST_NODE_TYPES.ForOfStatement &&
      loop.left === definition.parent &&
      declaredNameOf(definition.node.id) === definition.name
      ? loop.right
      : undefined;
  }
  if (definition.type !== DefinitionType.Parameter) {
    return undefined;
  }
  const { parent, params } = definition.node;
  const receiver =
    declaredNameOf(params[0]) === definition.name &&
    parent.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === definition.node
      ? plainMember(parent.callee)?.object
      : undefined;
  return receiver?.type === AST_NODE_TYPES.Identifier ? undefined : receiver;
}

function iteratedCollection(iterated: Node | undefined): Node | undefined {
  const element = iterated?.type === AST_NODE_TYPES.ArrayExpression ? iterated.elements : undefined;
  const [spread] = element ?? [];
  const source =
    element?.length === 1 && spread?.type === AST_NODE_TYPES.SpreadElement
      ? spread.argument
      : iterated;
  const view = source?.type === AST_NODE_TYPES.CallExpression ? plainMember(source.callee) : source;
  return view?.type === AST_NODE_TYPES.MemberExpression &&
    source?.type === AST_NODE_TYPES.CallExpression &&
    KEY_VIEWS.has(nameOf(view.property) ?? '')
    ? view.object
    : source;
}

function boundFunctionName(fn: Node): TSESTree.Identifier | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id ?? undefined;
  }
  const { parent } = fn;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id
    : undefined;
}

function givenVariables(context: SourceContext, variable: Variable): (Variable | undefined)[] {
  const definition = variable.defs[0];
  if (definition?.type !== DefinitionType.Parameter) {
    return [];
  }
  const { params } = definition.node;
  const index = params.findIndex((parameter) => parameter === definition.name);
  const name = boundFunctionName(definition.node);
  const uses = name === undefined ? [] : (findVariable(context, name, name.name)?.references ?? []);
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
  const definitions = findVariable(context, callee.object, callee.object.name)?.defs ?? [];
  const [definition] = definitions;
  return (
    definition !== undefined &&
    definitions.length === 1 &&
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
