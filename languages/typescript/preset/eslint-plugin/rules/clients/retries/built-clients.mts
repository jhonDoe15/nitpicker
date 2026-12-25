import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveFunction } from '../../analysis/constant-resolution.mts';
import { descendants } from '../../loops/shapes/loop-shapes.mts';
import { importedBindings } from '../../security/imported-names.mts';
import { memberName, staticKey, unwrapped, type Context } from '../../security/security-values.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isFunction, type FunctionNode } from '../../typed/syntax-views.mts';

export type ClientKind = 'aws' | 'model';
type MaybeNode = TSESTree.Node | undefined;

const MODEL_CLIENTS = new Map<string, ReadonlySet<string>>([
  ['openai', new Set(['default', 'OpenAI', 'AzureOpenAI'])],
  ['@anthropic-ai/sdk', new Set(['default', 'Anthropic'])],
]);
const AWS_PACKAGE = '@aws-sdk/client-';
export const RETRY_OPTIONS: ReadonlySet<string> = new Set([
  'maxRetries',
  'maxAttempts',
  'retryMode',
  'retryStrategy',
]);
export const PICKS_NEXT = /next|pick|choose|select|random|rotat|fallback/iu;
const ASSIGNMENTS = new Set(['=', '??=', '||=']);
const MAX_STEPS = 24;

export function isClientModule(module: string): boolean {
  return MODEL_CLIENTS.has(module) || module.startsWith(AWS_PACKAGE);
}

function clientKind(context: Context, callee: TSESTree.Node): ClientKind | undefined {
  const binding =
    callee.type === AST_NODE_TYPES.Identifier
      ? importedBindings(context.sourceCode.ast).get(callee.name)
      : undefined;
  if (binding === undefined) {
    return undefined;
  }
  if (MODEL_CLIENTS.get(binding.module)?.has(binding.name) === true) {
    return 'model';
  }
  return binding.module.startsWith(AWS_PACKAGE) && binding.name.endsWith('Client')
    ? 'aws'
    : undefined;
}

export function leavesOut(options: MaybeNode, unwanted: ReadonlySet<string>): boolean {
  if (options === undefined) {
    return true;
  }
  return (
    options.type === AST_NODE_TYPES.ObjectExpression &&
    options.properties.every((property) => {
      const key = staticKey(property);
      return key !== undefined && !unwanted.has(key);
    })
  );
}

export function isEmptyValue(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Literal && node.value === null) ||
    (node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined')
  );
}

function onlyValue(values: readonly MaybeNode[]): MaybeNode {
  const built = values.filter((value) => value === undefined || !isEmptyValue(value));
  return built.length === 1 ? built[0] : undefined;
}

function sharedKind(kinds: readonly (ClientKind | undefined)[]): ClientKind | undefined {
  const [first] = kinds;
  return kinds.every((kind) => kind === first) ? first : undefined;
}

export function assignmentTo(target: TSESTree.Node): TSESTree.AssignmentExpression | undefined {
  const { parent } = target;
  return parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === target
    ? parent
    : undefined;
}

function assignedValue(target: TSESTree.Node): MaybeNode {
  const { parent } = target;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.id === target) {
    return parent.init ?? undefined;
  }
  const assignment = assignmentTo(target);
  return assignment !== undefined && ASSIGNMENTS.has(assignment.operator)
    ? assignment.right
    : undefined;
}

function variableValue(context: Context, name: TSESTree.Identifier): MaybeNode {
  const variable = findVariable(context, name, name.name);
  if (
    variable?.defs.some(({ type }) => type !== TSESLint.Scope.DefinitionType.Variable) !== false
  ) {
    return undefined;
  }
  const writes = variable.references.filter((reference) => reference.isWrite());
  return onlyValue(writes.map(({ identifier }) => assignedValue(identifier)));
}

export function isOwnField(node: TSESTree.Node, name: string): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.object.type === AST_NODE_TYPES.ThisExpression &&
    memberName(node) === name
  );
}

function isParameterNamed({ parameter }: TSESTree.TSParameterProperty, name: string): boolean {
  return parameter.type === AST_NODE_TYPES.Identifier && parameter.name === name;
}

function writtenField(node: TSESTree.Node, name: string): MaybeNode[] {
  if (node.type === AST_NODE_TYPES.TSParameterProperty) {
    return isParameterNamed(node, name) ? [undefined] : [];
  }
  if (node.type === AST_NODE_TYPES.PropertyDefinition && staticKey(node) === name) {
    return node.value === null ? [] : [node.value];
  }
  return isOwnField(node, name) && assignmentTo(node) !== undefined ? [assignedValue(node)] : [];
}

function fieldValue(context: Context, field: TSESTree.MemberExpression): MaybeNode {
  const owner = ancestorsOf(field).find((node) => node.type === AST_NODE_TYPES.ClassBody);
  const name = memberName(field);
  if (owner === undefined || name === undefined) {
    return undefined;
  }
  const members = descendants(owner, context.sourceCode.visitorKeys, () => false);
  return onlyValue(members.flatMap((node) => writtenField(node, name)));
}

function returnedValues(context: Context, fn: FunctionNode): MaybeNode[] {
  if (fn.body.type !== AST_NODE_TYPES.BlockStatement) {
    return [fn.body];
  }
  return descendants(fn.body, context.sourceCode.visitorKeys, isFunction).flatMap((node) =>
    node.type === AST_NODE_TYPES.ReturnStatement ? [node.argument ?? undefined] : [],
  );
}

function possibleValues(context: Context, node: TSESTree.Node): MaybeNode[] {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return [variableValue(context, node)];
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return isOwnField(node, String(memberName(node))) ? [fieldValue(context, node)] : [];
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression) {
    return [node.left, node.right];
  }
  const called =
    node.type === AST_NODE_TYPES.CallExpression
      ? resolveFunction(context, unwrapped(node.callee))
      : undefined;
  return called !== undefined && isFunction(called) ? returnedValues(context, called) : [];
}

function isRebuiltAlike(context: Context, options: MaybeNode): boolean {
  const nodes =
    options === undefined ? [] : descendants(options, context.sourceCode.visitorKeys, () => false);
  return !nodes.some(
    (node) => node.type === AST_NODE_TYPES.CallExpression && PICKS_NEXT.test(calledName(node)),
  );
}

export function calledName({ callee }: TSESTree.CallExpression): string {
  const called = unwrapped(callee);
  if (called.type === AST_NODE_TYPES.MemberExpression) {
    return memberName(called) ?? '';
  }
  return called.type === AST_NODE_TYPES.Identifier ? called.name : '';
}

export function ownMethods(owner: TSESTree.ClassBody, name: string | undefined): TSESTree.Node[] {
  return owner.body.flatMap((member) =>
    member.type === AST_NODE_TYPES.MethodDefinition &&
    member.key.type === AST_NODE_TYPES.Identifier &&
    member.key.name === name &&
    member.value.body
      ? [member.value.body]
      : [],
  );
}

export function methodOf(call: TSESTree.CallExpression): TSESTree.Node[] {
  const owner = ancestorsOf(call).find((node) => node.type === AST_NODE_TYPES.ClassBody);
  const { callee } = call;
  if (
    owner?.type !== AST_NODE_TYPES.ClassBody ||
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.object.type !== AST_NODE_TYPES.ThisExpression
  ) {
    return [];
  }
  const name = memberName(callee);
  return ownMethods(owner, name);
}

type Known = Map<TSESTree.Node, ClientKind | undefined>;

function foundKind(context: Context, node: TSESTree.Node, known: Known): ClientKind | undefined {
  if (node.type === AST_NODE_TYPES.NewExpression) {
    const [options] = node.arguments;
    const isDefault = leavesOut(options, RETRY_OPTIONS) && isRebuiltAlike(context, options);
    return isDefault ? clientKind(context, node.callee) : undefined;
  }
  const values = possibleValues(context, node).filter(
    (each) => each === undefined || !isEmptyValue(each),
  );
  return sharedKind(values.map((each) => retryingClient(context, each, known)));
}

export function retryingClient(
  context: Context,
  value: MaybeNode,
  known: Known = new Map(),
): ClientKind | undefined {
  const node = unwrapped(value);
  if (node === undefined || known.has(node) || known.size > MAX_STEPS) {
    return node === undefined ? undefined : known.get(node);
  }
  known.set(node, undefined);
  const kind = foundKind(context, node, known);
  known.set(node, kind);
  return kind;
}
