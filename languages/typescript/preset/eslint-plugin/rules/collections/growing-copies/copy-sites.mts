import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext, SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { calledMember, memberName, methodCallOn } from '../costly-forms/repeated-runs.mts';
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
  const references = [variableNamed(sourceCode, declarator.id)]
    .filter((variable) => variable !== undefined)
    .flatMap((variable) => variable.references);
  const writes: TSESTree.AssignmentExpression[] = [];
  const chained: boolean[] = [];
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
    chained.push(method?.call !== undefined && CHAINED.has(method.name ?? ''));
    return method?.call !== undefined && ADDING.has(method.name ?? '');
  });
  const [only, more] = writes;
  return onlyAdds && chained.includes(true) && more === undefined ? only : undefined;
}

function copiedSource(copy: TSESTree.NewExpression): TSESTree.Node | undefined {
  const [source, more] = copy.arguments;
  const { callee } = copy;
  const collection = callee.type === AST_NODE_TYPES.Identifier && COLLECTIONS.has(callee.name);
  return collection && more === undefined ? source : undefined;
}

export function collectionCopy(
  context: FileContext,
  copy: TSESTree.NewExpression,
): Copied | undefined {
  const source = copiedSource(copy);
  const site = source && (chainedWrite(copy) ?? localWrite(context.sourceCode, copy));
  if (!(source && site)) {
    return undefined;
  }
  const name = context.sourceCode.getText(source);
  return context.sourceCode.getText(site.left) === name &&
    growsEveryPass(context, { site, listeners: false })
    ? { name, copy: `new ${context.sourceCode.getText(copy.callee)}` }
    : undefined;
}

type Joined = { readonly buffer: TSESTree.Identifier; readonly parts: TSESTree.ArrayExpression };

function joinOf({ callee, arguments: [parts] }: TSESTree.CallExpression): Joined | undefined {
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.object.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return callee.object.name === 'Buffer' &&
    memberName(callee) === 'concat' &&
    parts?.type === AST_NODE_TYPES.ArrayExpression
    ? { buffer: callee.object, parts }
    : undefined;
}

function keptSite(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
): TSESTree.AssignmentExpression | undefined {
  const join = joinOf(call);
  const site = join && assignedFrom(call);
  if (!join || !site || isForeignBuffer(sourceCode, join.buffer)) {
    return undefined;
  }
  const name = sourceCode.getText(site.left);
  const keeps = join.parts.elements.some(
    (part) => part !== null && sourceCode.getText(part) === name,
  );
  return keeps ? site : undefined;
}

export function joinedBytes(
  context: FileContext,
  call: TSESTree.CallExpression,
): string | undefined {
  const site = keptSite(context.sourceCode, call);
  const region = site && repeatedRegion(site, true);
  if (!site || !region || readsUntilEnough(context.sourceCode, region, site)) {
    return undefined;
  }
  return growsEveryPass(context, { site, listeners: true })
    ? context.sourceCode.getText(site.left)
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

function concatenated(site: TSESTree.AssignmentExpression): TSESTree.Node | undefined {
  const { right, operator } = site;
  const callee =
    operator === '=' && right.type === AST_NODE_TYPES.CallExpression
      ? calledMember(right)
      : undefined;
  return callee && memberName(callee) === 'concat' ? callee.object : undefined;
}

export function propertyConcat(
  context: FileContext,
  site: TSESTree.AssignmentExpression,
  isArray: (node: TSESTree.Node, start: TSESTree.Node | undefined) => boolean,
): string | undefined {
  const { left } = site;
  const object = concatenated(site);
  if (left.type !== AST_NODE_TYPES.MemberExpression || !object) {
    return undefined;
  }
  const name = context.sourceCode.getText(left);
  return context.sourceCode.getText(object) === name &&
    growsEveryPass(context, { site, listeners: false }) &&
    isArray(left, fieldStart(left))
    ? name
    : undefined;
}
