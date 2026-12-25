import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  depthFirst,
  nameOf,
  staticMethod,
  variableNamed,
  type SourceCode,
} from '../../../typed/node-views.mts';
import {
  astChildren,
  functionName,
  isCloseName,
  isFunctionNode,
  unwrapExpression,
  type NonRoot,
} from '../../scope/close-scopes.mts';
import {
  collectionsOf,
  destructuredFromThis,
  useKind,
  usesOf,
  type Binding,
} from '../../scope/collections.mts';
import { isOnRejectionPath } from '../cache-bindings.mts';
import { outlivesItsMaker } from './makers.mts';

type FoundMap = {
  readonly uses: readonly NonRoot[];
  readonly container: TSESTree.Node;
  readonly binding: Binding;
};

const READING = new Set<string | undefined>([
  'get',
  'has',
  'size',
  'keys',
  'values',
  'entries',
  'forEach',
]);
const TEST_RESET = /for_?tests?(?:ing)?$/iu;
const KEPT_FAILURES = /fail|error|reject|negative/iu;

function isNewMap(value: TSESTree.Node | undefined): boolean {
  const made = value && unwrapExpression(value);
  return made?.type === AST_NODE_TYPES.NewExpression && nameOf(made.callee) === 'Map';
}

function variableMap(sourceCode: SourceCode, receiver: TSESTree.Identifier): FoundMap | undefined {
  const variable = variableNamed(sourceCode, receiver);
  const node = variable?.defs[0]?.node;
  if (
    variable === undefined ||
    node?.type !== AST_NODE_TYPES.VariableDeclarator ||
    !isNewMap(node.init ?? undefined)
  ) {
    return undefined;
  }
  const binding = { name: variable.name, node, variable, kind: 'Map' };
  const container = variable.scope.block;
  return { binding, container, uses: usesOf(binding, container) };
}

function fieldMap(sourceCode: SourceCode, receiver: TSESTree.MemberExpression) {
  const container = ancestorsOf(receiver).find(({ type }) => type === AST_NODE_TYPES.ClassBody);
  const name = nameOf(receiver.property);
  const binding =
    container &&
    collectionsOf(sourceCode, container).find(
      (found) => found.name === name && found.kind === 'Map',
    );
  return container === undefined || binding === undefined
    ? undefined
    : { binding, container, uses: usesOf(binding, container) };
}

function mapOf(sourceCode: SourceCode, receiver: TSESTree.Node): FoundMap | undefined {
  if (receiver.type === AST_NODE_TYPES.Identifier) {
    return variableMap(sourceCode, receiver);
  }
  return receiver.type === AST_NODE_TYPES.MemberExpression &&
    receiver.object.type === AST_NODE_TYPES.ThisExpression &&
    !receiver.computed
    ? fieldMap(sourceCode, receiver)
    : undefined;
}

function isClosing(use: TSESTree.Node): boolean {
  return ancestorsOf(use)
    .filter(isFunctionNode)
    .map(functionName)
    .some((name) => isCloseName(name) || (name !== undefined && TEST_RESET.test(name)));
}

function isDeclaration(use: NonRoot): boolean {
  return use.parent.type === AST_NODE_TYPES.VariableDeclarator && use.parent.id === use;
}

function isInConstructor(use: NonRoot): boolean {
  const holder = ancestorsOf(use).find(isFunctionNode)?.parent;
  return holder?.type === AST_NODE_TYPES.MethodDefinition && holder.kind === 'constructor';
}

function keepsEntries(use: NonRoot): boolean {
  const found = useKind(use);
  switch (found.kind) {
    case 'read':
      return READING.has(found.method);
    case 'add':
      return found.method === 'set' && !isOnRejectionPath(use);
    case 'remove':
      return isClosing(use);
    case 'reassign':
      return isInConstructor(use);
    default:
      return isDeclaration(use);
  }
}

function isPrivateField(container: TSESTree.Node, name: string | undefined): boolean {
  const members = container.type === AST_NODE_TYPES.ClassBody ? container.body : [];
  return members.some(
    (member) =>
      member.type === AST_NODE_TYPES.PropertyDefinition &&
      nameOf(member.key) === name &&
      (member.key.type === AST_NODE_TYPES.PrivateIdentifier || member.accessibility === 'private'),
  );
}

function isReadThroughAnother(container: TSESTree.Node, name: string | undefined): boolean {
  return [...depthFirst(container, astChildren)].some(
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      node.object.type !== AST_NODE_TYPES.ThisExpression &&
      nameOf(node.property) === name,
  );
}

function isExported(binding: Binding): boolean {
  return binding.node.parent?.parent?.type === AST_NODE_TYPES.ExportNamedDeclaration;
}

function isOwn({ container, binding }: FoundMap): boolean {
  if (container.type !== AST_NODE_TYPES.ClassBody) {
    return !isExported(binding);
  }
  return (
    isPrivateField(container, binding.name) &&
    !destructuredFromThis(container, binding.name) &&
    !isReadThroughAnother(container, binding.name)
  );
}

export function isKeptMap(sourceCode: SourceCode, call: TSESTree.CallExpression): boolean {
  const receiver = staticMethod(call)?.receiver;
  const map = receiver && mapOf(sourceCode, unwrapExpression(receiver));
  return (
    map !== undefined &&
    !KEPT_FAILURES.test(map.binding.name ?? '') &&
    isOwn(map) &&
    map.uses.every(keepsEntries) &&
    outlivesItsMaker(sourceCode, call, map.container)
  );
}
