import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../analysis/constant-resolution.mts';
import { nameText, wordsOf } from './names.mts';

const BOUNDARY_CHARACTERS = '/\\.:-_@?#=&';
const SEPARATOR_WORDS = new Set(['sep', 'separator', 'slash', 'delimiter']);
const MAX_DEPTH = 6;

function endsWithBoundaryCharacter(text: string): boolean {
  return text === '' || BOUNDARY_CHARACTERS.includes(text.at(-1) ?? '');
}

function namesSeparator(node: TSESTree.Node): boolean {
  const name = nameText(node);
  return name !== undefined && wordsOf(name).some((word) => SEPARATOR_WORDS.has(word));
}

type Pending = { readonly node: TSESTree.Node; readonly depth: number };
type Step = { readonly ends: boolean; readonly next: readonly TSESTree.Node[] };

const SEPARATOR_STEP: Step = { ends: true, next: [] };
const PLAIN_STEP: Step = { ends: false, next: [] };
const JOINING_CALLS = new Set(['concat', 'join', 'resolve']);

function templateStep(node: TSESTree.TemplateLiteral): Step {
  const last = node.quasis.at(-1)?.value.cooked ?? '';
  const expression = node.expressions.at(-1);
  if (last !== '') {
    return { ends: endsWithBoundaryCharacter(last), next: [] };
  }
  return expression === undefined ? SEPARATOR_STEP : { ends: false, next: [expression] };
}

function callStep(node: TSESTree.CallExpression): Step {
  if (namesSeparator(node.callee)) {
    return SEPARATOR_STEP;
  }
  const name = nameText(node.callee);
  const last = node.arguments.at(-1);
  return name !== undefined && JOINING_CALLS.has(name) && last !== undefined
    ? { ends: false, next: [last] }
    : PLAIN_STEP;
}

function assignedStep(context: SourceContext, node: TSESTree.Identifier): Step {
  const references = findVariable(context, node, node.name)?.references ?? [];
  return {
    ends: false,
    next: references.flatMap((reference) => {
      const written = reference.writeExpr ?? undefined;
      return written === undefined ? [] : [written];
    }),
  };
}

function operandsOf(node: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.BinaryExpression && node.operator === '+') {
    return [node.right];
  }
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  return node.type === AST_NODE_TYPES.LogicalExpression ? [node.left, node.right] : undefined;
}

const ELEMENT_CALLBACKS = new Set(['some', 'every', 'find', 'findIndex', 'filter']);

function mappedValue(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const [callback] = call.arguments;
  return call.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameText(call.callee) === 'map' &&
    callback?.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    callback.body.type !== AST_NODE_TYPES.BlockStatement
    ? callback.body
    : undefined;
}

function builtElements(node: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    const mapped = mappedValue(node);
    return mapped === undefined ? undefined : [mapped];
  }
  if (node.type !== AST_NODE_TYPES.ArrayExpression || node.elements.length === 0) {
    return undefined;
  }
  const elements = node.elements.flatMap((element) =>
    element === null || element.type === AST_NODE_TYPES.SpreadElement ? [] : [element],
  );
  return elements.length === node.elements.length ? elements : undefined;
}

function iteratedElements(
  context: SourceContext,
  node: TSESTree.Identifier,
): readonly TSESTree.Node[] | undefined {
  const name = findVariable(context, node, node.name)?.defs[0]?.name as TSESTree.Node | undefined;
  const callback = name?.parent;
  const call = callback?.parent;
  if (
    callback?.type !== AST_NODE_TYPES.ArrowFunctionExpression ||
    callback.params[0] !== name ||
    call?.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression ||
    !ELEMENT_CALLBACKS.has(nameText(call.callee) ?? '')
  ) {
    return undefined;
  }
  const { object } = call.callee;
  const list = object.type === AST_NODE_TYPES.Identifier ? object : undefined;
  const variable = list === undefined ? undefined : findVariable(context, list, list.name);
  const changed = variable?.references.some((reference) => {
    const { parent } = reference.identifier as TSESTree.Node;
    return (
      parent?.type === AST_NODE_TYPES.MemberExpression &&
      ['push', 'unshift', 'splice'].includes(nameText(parent) ?? '')
    );
  });
  return changed === true ? undefined : builtElements(resolveConstant(context, object));
}

function boundaryStep(context: SourceContext, resolved: TSESTree.Node): Step {
  const text = stringValue(resolved);
  if (text !== undefined) {
    return { ends: endsWithBoundaryCharacter(text), next: [] };
  }
  if (resolved.type === AST_NODE_TYPES.TemplateLiteral) {
    return templateStep(resolved);
  }
  if (resolved.type === AST_NODE_TYPES.CallExpression) {
    return callStep(resolved);
  }
  const operands = operandsOf(resolved);
  if (operands !== undefined) {
    return { ends: false, next: operands };
  }
  if (namesSeparator(resolved)) {
    return SEPARATOR_STEP;
  }
  if (resolved.type !== AST_NODE_TYPES.Identifier) {
    return PLAIN_STEP;
  }
  const elements = iteratedElements(context, resolved);
  return elements === undefined
    ? assignedStep(context, resolved)
    : { ends: elements.every((element) => endsWithBoundary(context, element)), next: [] };
}

export function endsWithBoundary(context: SourceContext, node: TSESTree.Node): boolean {
  const pending: Pending[] = [{ node, depth: 0 }];
  for (const item of pending) {
    if (item.depth > MAX_DEPTH) {
      return true;
    }
    const step = boundaryStep(context, resolveConstant(context, item.node));
    if (step.ends) {
      return true;
    }
    for (const next of step.next) {
      pending.push({ node: next, depth: item.depth + 1 });
    }
  }
  return false;
}

const LEADING_BOUNDARY = /^[.@/]/u;

function templateStartsWithBoundary(node: TSESTree.TemplateLiteral): boolean {
  return node.quasis.slice(0, 1).some((quasi) => LEADING_BOUNDARY.test(String(quasi.value.cooked)));
}

export function startsWithBoundary(context: SourceContext, node: TSESTree.Node): boolean {
  const pending = [node];
  for (const item of pending) {
    const resolved = resolveConstant(context, item);
    const text = stringValue(resolved);
    if (text !== undefined) {
      return text === '' || LEADING_BOUNDARY.test(text);
    }
    if (resolved.type === AST_NODE_TYPES.TemplateLiteral) {
      return templateStartsWithBoundary(resolved);
    }
    if (resolved.type === AST_NODE_TYPES.BinaryExpression && resolved.operator === '+') {
      pending.push(resolved.left);
    }
  }
  return false;
}
