import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { memberName, methodCallOn } from '../costly-forms/repeated-runs.mts';
import { isForeignBuffer, readsUntilEnough } from './kept-short.mts';
import { assignedFrom, growsEveryPass, repeatedRegion } from './regions.mts';

export type Copied = { readonly name: string; readonly copy: string };

const COLLECTIONS = new Set(['Map', 'Set']);
const ADDING = new Set(['add', 'delete', 'set']);
const CHAINED = new Set(['add', 'set']);

function chainedWrite(copy: TSESTree.NewExpression): TSESTree.AssignmentExpression | undefined {
  const method = methodCallOn(copy);
  return method?.call !== undefined && CHAINED.has(method.name ?? '')
    ? assignedFrom(method.call)
    : undefined;
}

function localWrite(
  sourceCode: SourceCode,
  copy: TSESTree.NewExpression,
): TSESTree.AssignmentExpression | undefined {
  const declarator = copy.parent;
  if (
    declarator.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  const references = variableNamed(sourceCode, declarator.id)?.references ?? [];
  const writes: TSESTree.AssignmentExpression[] = [];
  let grows = false;
  const onlyAdds = references.every((reference) => {
    const { identifier } = reference;
    if (reference.init === true || identifier.type !== AST_NODE_TYPES.Identifier) {
      return true;
    }
    const write = assignedFrom(identifier);
    if (write !== undefined) {
      writes.push(write);
      return true;
    }
    const method = methodCallOn(identifier);
    grows ||= method?.call !== undefined && CHAINED.has(method.name ?? '');
    return method?.call !== undefined && ADDING.has(method.name ?? '');
  });
  const [only, more] = writes;
  return onlyAdds && grows && more === undefined ? only : undefined;
}

export function collectionCopy(
  sourceCode: SourceCode,
  copy: TSESTree.NewExpression,
): Copied | undefined {
  const [source, more] = copy.arguments;
  const { callee } = copy;
  if (
    callee.type !== AST_NODE_TYPES.Identifier ||
    !COLLECTIONS.has(callee.name) ||
    source === undefined ||
    more !== undefined
  ) {
    return undefined;
  }
  const site = chainedWrite(copy) ?? localWrite(sourceCode, copy);
  const name = sourceCode.getText(source);
  return site !== undefined &&
    sourceCode.getText(site.left) === name &&
    growsEveryPass(sourceCode, { site, listeners: false })
    ? { name, copy: `new ${callee.name}` }
    : undefined;
}

export function joinedBytes(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): string | undefined {
  const { callee } = call;
  const [parts] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.object.type !== AST_NODE_TYPES.Identifier ||
    callee.object.name !== 'Buffer' ||
    memberName(callee) !== 'concat' ||
    parts?.type !== AST_NODE_TYPES.ArrayExpression
  ) {
    return undefined;
  }
  const site = assignedFrom(call);
  const name = site && sourceCode.getText(site.left);
  const keeps = parts.elements.some((part) => part !== null && sourceCode.getText(part) === name);
  if (!keeps || !site || isForeignBuffer(sourceCode, callee.object)) {
    return undefined;
  }
  const region = repeatedRegion(site, true);
  return region !== undefined &&
    !readsUntilEnough(sourceCode, region, site) &&
    growsEveryPass(sourceCode, { site, listeners: true })
    ? name
    : undefined;
}

function fieldStart(member: TSESTree.MemberExpression): TSESTree.Node | undefined {
  const name = memberName(member);
  const owner = ancestorsOf(member).find(
    (node): node is TSESTree.ClassBody => node.type === AST_NODE_TYPES.ClassBody,
  );
  const field = owner?.body.find(
    (element): element is TSESTree.PropertyDefinition =>
      element.type === AST_NODE_TYPES.PropertyDefinition &&
      element.key.type === AST_NODE_TYPES.Identifier &&
      element.key.name === name,
  );
  return member.object.type === AST_NODE_TYPES.ThisExpression
    ? (field?.value ?? undefined)
    : undefined;
}

export function propertyConcat(
  sourceCode: SourceCode,
  site: TSESTree.AssignmentExpression,
  isArray: (node: TSESTree.Node, start: TSESTree.Node | undefined) => boolean,
): string | undefined {
  const { left, right, operator } = site;
  if (
    operator !== '=' ||
    left.type !== AST_NODE_TYPES.MemberExpression ||
    right.type !== AST_NODE_TYPES.CallExpression ||
    right.callee.type !== AST_NODE_TYPES.MemberExpression ||
    memberName(right.callee) !== 'concat'
  ) {
    return undefined;
  }
  const name = sourceCode.getText(left);
  return sourceCode.getText(right.callee.object) === name &&
    growsEveryPass(sourceCode, { site, listeners: false }) &&
    isArray(left, fieldStart(left))
    ? name
    : undefined;
}
