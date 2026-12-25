import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf, scopeChain, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
import {
  astChildren,
  isFunctionNode,
  unwrapExpression,
  type NonRoot,
} from '../../scope/close-scopes.mts';
import { isDeclaration } from '../../growth/growth-facts.mts';
import {
  collectionsOf,
  destructuredFromThis,
  useKind,
  usesOf,
  type Binding,
} from '../../scope/collections.mts';
import { isOnRejectionPath } from '../cache-bindings.mts';
import { handedOutBy, isLastingOwner, isStoredAfterReturn, type HandedOut } from './makers.mts';
import { removesOnlyAtTheEnd } from './owners/removals.mts';

type Declared = {
  readonly variable: TSESLint.Scope.Variable;
  readonly node: TSESTree.VariableDeclarator;
};
type Place = {
  readonly container: TSESTree.Node;
  readonly name: string;
  readonly declared?: Declared;
};
type FoundMap = { readonly kept: boolean; readonly handedOut: HandedOut };

const READING = new Set<string | undefined>([
  'get',
  'has',
  'size',
  'keys',
  'values',
  'entries',
  'forEach',
]);
const KEPT_FAILURES = /fail|error|reject|negative/iu;

function isNewMap(value: TSESTree.VariableDeclarator['init']): boolean {
  const made = value === null ? undefined : unwrapExpression(value);
  return made?.type === AST_NODE_TYPES.NewExpression && nameOf(made.callee) === 'Map';
}

function variablePlace(sourceCode: SourceCode, name: TSESTree.Identifier): Place | undefined {
  const variable = variableNamed(sourceCode, name);
  const node = variable?.defs[0]?.node;
  return variable !== undefined && node?.type === AST_NODE_TYPES.VariableDeclarator
    ? { container: variable.scope.block, name: variable.name, declared: { variable, node } }
    : undefined;
}

function fieldPlace(receiver: TSESTree.MemberExpression): Place | undefined {
  const container = ancestorsOf(receiver).find(({ type }) => type === AST_NODE_TYPES.ClassBody);
  return receiver.object.type === AST_NODE_TYPES.ThisExpression &&
    !receiver.computed &&
    container !== undefined
    ? { container, name: String(nameOf(receiver.property)) }
    : undefined;
}

function placeOf(sourceCode: SourceCode, receiver: TSESTree.Node): Place | undefined {
  if (receiver.type === AST_NODE_TYPES.Identifier) {
    return variablePlace(sourceCode, receiver);
  }
  return receiver.type === AST_NODE_TYPES.MemberExpression ? fieldPlace(receiver) : undefined;
}

function bindingAt(sourceCode: SourceCode, place: Place): Binding | undefined {
  const { container, name, declared } = place;
  if (declared === undefined) {
    return collectionsOf(sourceCode, container).find(
      (found) => found.name === name && found.kind === 'Map',
    );
  }
  return isNewMap(declared.node.init) ? { ...declared, name, kind: 'Map' } : undefined;
}

function isBuiltInMap(sourceCode: SourceCode, { node }: Binding): boolean {
  const scopes = scopeChain(sourceCode.getScope(node));
  return !scopes.some((scope) => (scope.set.get('Map')?.defs.length ?? 0) > 0);
}

function isInConstructor(use: NonRoot): boolean {
  const holder = ancestorsOf(use).find(isFunctionNode)?.parent;
  return holder?.type === AST_NODE_TYPES.MethodDefinition && holder.kind === 'constructor';
}

function keepsEntries(use: NonRoot, container: TSESTree.Node): boolean {
  const found = useKind(use);
  switch (found.kind) {
    case 'read':
      return READING.has(found.method);
    case 'add':
      return found.method === 'set' && !isOnRejectionPath(use);
    case 'remove':
      return removesOnlyAtTheEnd(use, container);
    case 'reassign':
      return isInConstructor(use);
    case 'escape':
      return isDeclaration(use);
  }
}

function isPrivateField(container: TSESTree.Node, name: string | undefined): boolean {
  return astChildren(container).some(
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
  return binding.node.parent.parent?.type === AST_NODE_TYPES.ExportNamedDeclaration;
}

function isOwn(container: TSESTree.Node, binding: Binding): boolean {
  if (container.type !== AST_NODE_TYPES.ClassBody) {
    return !isExported(binding);
  }
  return (
    isPrivateField(container, binding.name) &&
    !destructuredFromThis(container, binding.name) &&
    !isReadThroughAnother(container, binding.name)
  );
}

function keepsFailures(sourceCode: SourceCode, place: Place): boolean {
  const { container, name } = place;
  const binding = KEPT_FAILURES.test(name) ? undefined : bindingAt(sourceCode, place);
  return (
    binding !== undefined &&
    isBuiltInMap(sourceCode, binding) &&
    isOwn(container, binding) &&
    usesOf(binding, container).every((use) => keepsEntries(use, container)) &&
    isLastingOwner(sourceCode, container)
  );
}

export type MapReader = (call: TSESTree.Node, receiver: TSESTree.Node) => TSESTree.Node | undefined;

export function keptMapsIn(sourceCode: SourceCode): MapReader {
  const known = new WeakMap<TSESTree.Node, Map<string, FoundMap>>();
  return (call, receiver) => {
    const place = placeOf(sourceCode, unwrapExpression(receiver));
    if (place === undefined) {
      return undefined;
    }
    const { container, name } = place;
    const maps = known.get(container) ?? new Map<string, FoundMap>();
    const found = maps.get(name) ?? {
      kept: keepsFailures(sourceCode, place),
      handedOut: handedOutBy(container),
    };
    known.set(container, maps.set(name, found));
    return found.kept && isStoredAfterReturn(call, container, found.handedOut)
      ? container
      : undefined;
  };
}
