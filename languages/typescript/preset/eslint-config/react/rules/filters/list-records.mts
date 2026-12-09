import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Rule, Scope } from 'eslint';
import { withReportFilter } from '../../../typed/rule-views.mts';
import { chainOf, isNode } from '../../../../eslint-plugin/rules/typed/node-views.mts';

type Node = TSESTree.Node;
type SourceContext = Pick<Rule.RuleContext, 'sourceCode'>;
type TypeNode = TSESTree.TypeNode;
type ArrayItem = TSESTree.ArrayExpression['elements'][number];

const appendingMethods = new Set(['push', 'unshift']);
const arrayTypeNames = new Set(['Array', 'ReadonlyArray']);

function branchesOf(node: ArrayItem): ArrayItem[] {
  if (node?.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  return node?.type === AST_NODE_TYPES.LogicalExpression ? [node.left, node.right] : [];
}

function isElementItem(node: ArrayItem): boolean {
  const pending = [node];
  for (const item of pending) {
    if (item?.type === AST_NODE_TYPES.JSXElement || item?.type === AST_NODE_TYPES.JSXFragment) {
      return true;
    }
    for (const branch of branchesOf(item)) {
      pending.push(branch);
    }
  }
  return false;
}

function isBranchOf(child: Node, parent: Node): boolean {
  return (
    parent.type === AST_NODE_TYPES.LogicalExpression ||
    (parent.type === AST_NODE_TYPES.ConditionalExpression && parent.test !== child)
  );
}

function arrayHolding(element: Node): TSESTree.ArrayExpression | undefined {
  const items = chainOf<Node>(element, (item) =>
    item.parent !== undefined && isBranchOf(item, item.parent) ? item.parent : undefined,
  );
  const holder = items.at(-1)?.parent;
  return holder?.type === AST_NODE_TYPES.ArrayExpression ? holder : undefined;
}

const labelItems = new Set<string>([
  AST_NODE_TYPES.Literal,
  AST_NODE_TYPES.TemplateLiteral,
  AST_NODE_TYPES.CallExpression,
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.Identifier,
]);
const iteratorMethods = new Set(['map', 'flatMap']);

function isLabel(item: ArrayItem): boolean {
  if (item === null || !labelItems.has(item.type)) {
    return false;
  }
  if (item.type === AST_NODE_TYPES.Literal) {
    return item.value !== null;
  }
  return item.type !== AST_NODE_TYPES.Identifier || item.name !== 'undefined';
}

function isJsxChild(node: Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.JSXExpressionContainer &&
    parent.parent.type !== AST_NODE_TYPES.JSXAttribute
  );
}

function isNamedCall(node: Node | undefined, names: ReadonlySet<string>): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    !node.callee.computed &&
    node.callee.property.type === AST_NODE_TYPES.Identifier &&
    names.has(node.callee.property.name)
  );
}

function callbackOf(array: TSESTree.ArrayExpression): Node | undefined {
  const { parent } = array;
  if (parent.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === array) {
    return parent;
  }
  const body = parent.type === AST_NODE_TYPES.ReturnStatement ? parent.parent : undefined;
  return body?.type === AST_NODE_TYPES.BlockStatement ? body.parent : undefined;
}

function isDataPlace(array: TSESTree.ArrayExpression): boolean {
  const { parent } = array;
  if (parent.type === AST_NODE_TYPES.ArrayExpression) {
    return !isJsxChild(parent);
  }
  if (isNamedCall(parent, appendingMethods)) {
    return true;
  }
  const callback = callbackOf(array);
  const call = callback?.parent;
  return (
    call !== undefined &&
    isNamedCall(call, iteratorMethods) &&
    call.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[0] === callback &&
    !isJsxChild(call)
  );
}

function isPair(array: TSESTree.ArrayExpression): boolean {
  const [first, second] = array.elements;
  return (
    array.elements.length === 2 &&
    first !== undefined &&
    second !== undefined &&
    isLabel(first) &&
    isElementItem(second) &&
    isDataPlace(array)
  );
}

function aliasedType(program: TSESTree.Program, name: string): TypeNode | undefined {
  for (const statement of program.body) {
    const declaration =
      statement.type === AST_NODE_TYPES.ExportNamedDeclaration ? statement.declaration : statement;
    if (
      declaration?.type === AST_NODE_TYPES.TSTypeAliasDeclaration &&
      declaration.id.name === name
    ) {
      return declaration.typeAnnotation;
    }
  }
  return undefined;
}

function unwrapped(program: TSESTree.Program, type: TypeNode): TypeNode | undefined {
  if (type.type === AST_NODE_TYPES.TSTypeOperator) {
    return type.typeAnnotation;
  }
  return type.type === AST_NODE_TYPES.TSTypeReference &&
    type.typeName.type === AST_NODE_TYPES.Identifier
    ? aliasedType(program, type.typeName.name)
    : undefined;
}

function resolved(program: TSESTree.Program, type: TypeNode): TypeNode {
  const seen = new Set<TypeNode>();
  const steps = chainOf(type, (step) => {
    if (seen.has(step)) {
      return undefined;
    }
    seen.add(step);
    return unwrapped(program, step);
  });
  return steps.reduce((_last, step) => step, type);
}

function isTupleType(program: TSESTree.Program, type: TypeNode | undefined): boolean {
  return type !== undefined && resolved(program, type).type === AST_NODE_TYPES.TSTupleType;
}

function isTupleListType(program: TSESTree.Program, type: TypeNode | undefined): boolean {
  if (type === undefined) {
    return false;
  }
  const list = resolved(program, type);
  if (list.type === AST_NODE_TYPES.TSArrayType) {
    return isTupleType(program, list.elementType);
  }
  return (
    list.type === AST_NODE_TYPES.TSTypeReference &&
    list.typeName.type === AST_NODE_TYPES.Identifier &&
    arrayTypeNames.has(list.typeName.name) &&
    isTupleType(program, list.typeArguments?.params[0])
  );
}

function declaredType(node: Node | undefined): TypeNode | undefined {
  if (node?.type === AST_NODE_TYPES.VariableDeclarator) {
    return node.id.typeAnnotation?.typeAnnotation;
  }
  return node?.type === AST_NODE_TYPES.TSAsExpression ||
    node?.type === AST_NODE_TYPES.TSSatisfiesExpression
    ? node.typeAnnotation
    : undefined;
}

function isTupleTyped(context: SourceContext, array: TSESTree.ArrayExpression): boolean {
  const program = programOf(context);
  const { parent } = array;
  if (isTupleType(program, declaredType(parent))) {
    return true;
  }
  if (parent.type === AST_NODE_TYPES.ArrayExpression) {
    return isTupleListType(program, declaredType(parent.parent));
  }
  return (
    parent.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments.includes(array) &&
    isTupleListType(program, declaredType(appendedList(context, parent.callee)))
  );
}

function appendedList(context: SourceContext, callee: TSESTree.Expression): Node | undefined {
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.type !== AST_NODE_TYPES.Identifier ||
    !appendingMethods.has(callee.property.name) ||
    callee.object.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return declarationOf(context, callee.object);
}

function programNode(program: unknown): TSESTree.Program {
  if (!isNode(program) || program.type !== AST_NODE_TYPES.Program) {
    throw new TypeError('The source has no program node.');
  }
  return program;
}

function programOf(context: SourceContext): TSESTree.Program {
  return programNode(context.sourceCode.ast);
}

function declarationOf(context: SourceContext, name: TSESTree.Identifier): Node | undefined {
  const scopes = chainOf<Scope.Scope>(
    context.sourceCode.getScope(name),
    (scope) => scope.upper ?? undefined,
  );
  const variable = scopes.map((scope) => scope.set.get(name.name)).find(Boolean);
  const declaration = variable?.defs[0]?.node;
  return isNode(declaration) ? declaration : undefined;
}

function isRecordItem(context: SourceContext, node: unknown): boolean {
  if (!isNode(node)) {
    return false;
  }
  const array = arrayHolding(node);
  return array !== undefined && (isPair(array) || isTupleTyped(context, array));
}

export function outsideRecords(rule: Rule.RuleModule): Rule.RuleModule {
  return withReportFilter(rule, (context) => (descriptor) => {
    return 'node' in descriptor && isRecordItem(context, descriptor.node) ? undefined : descriptor;
  });
}
