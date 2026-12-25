import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../analysis/constant-resolution.mts';
import { isChanged } from '../analysis/mutations/changed-uses.mts';
import { nameText } from './names.mts';
import { wordsOf } from '../../../../../../shared/naming/name-words.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

const BOUNDARY_CHARACTERS = '/\\.:-_@?#=&';
const SEPARATOR_WORDS = new Set(['sep', 'separator', 'slash', 'delimiter']);
const MAX_DEPTH = 6;

function endsWithBoundaryCharacter(text: string): boolean {
  return BOUNDARY_CHARACTERS.includes(text.slice(-1));
}

function namesSeparator(node: TSESTree.Node): boolean {
  const name = nameText(node);
  return name !== undefined && wordsOf(name).some((word) => SEPARATOR_WORDS.has(word));
}

type Step = {
  readonly ends: boolean;
  readonly next: readonly TSESTree.Node[];
  readonly elements?: readonly TSESTree.Node[] | undefined;
};

const SEPARATOR_STEP: Step = { ends: true, next: [] };
const PLAIN_STEP: Step = { ends: false, next: [] };
const JOINING_CALLS = new Set(['concat', 'join', 'resolve']);

function templateStep(node: TSESTree.TemplateLiteral): Step {
  const last = node.quasis
    .slice(-1)
    .map((quasi) => String(quasi.value.cooked))
    .join('');
  if (last !== '') {
    return { ends: endsWithBoundaryCharacter(last), next: [] };
  }
  return { ends: node.expressions.length === 0, next: node.expressions.slice(-1) };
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

function elementCallee(name: TSESTree.Node | undefined): TSESTree.MemberExpression | undefined {
  const callback = name?.parent;
  if (callback?.type !== AST_NODE_TYPES.ArrowFunctionExpression || callback.params[0] !== name) {
    return undefined;
  }
  const { parent: call } = callback;
  return call.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    ELEMENT_CALLBACKS.has(String(nameText(call.callee)))
    ? call.callee
    : undefined;
}

function iteratedElements(
  context: SourceContext,
  node: TSESTree.Identifier,
): readonly TSESTree.Node[] | undefined {
  const callee = elementCallee(findVariable(context, node, node.name)?.defs[0]?.name);
  return callee === undefined || isChanged(context, callee.object)
    ? undefined
    : builtElements(resolveConstant(context, callee.object));
}

function nameStep(context: SourceContext, name: TSESTree.Identifier): Step {
  const elements = iteratedElements(context, name);
  return elements === undefined ? assignedStep(context, name) : { ends: false, next: [], elements };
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
  return resolved.type === AST_NODE_TYPES.Identifier ? nameStep(context, resolved) : PLAIN_STEP;
}

type Goal = { readonly node: TSESTree.Node; ends: boolean; readonly parts: (readonly Goal[])[] };

function goalOf(node: TSESTree.Node): Goal {
  return { node, ends: false, parts: [] };
}

function walkGoal(context: SourceContext, goal: Goal): void {
  const levels: ReadonlySet<TSESTree.Node>[] = [new Set([goal.node])];
  for (const level of levels) {
    const steps = [...level].map((item) => boundaryStep(context, resolveConstant(context, item)));
    const below = new Set(steps.flatMap(({ next }) => next));
    const iterated = steps
      .map(({ elements }) => elements)
      .filter((elements) => elements !== undefined);
    appendAll(
      goal.parts,
      iterated.map((elements) => elements.map(goalOf)),
    );
    goal.ends = steps.some(({ ends }) => ends) || (below.size > 0 && levels.length > MAX_DEPTH);
    if (!goal.ends && below.size > 0) {
      levels.push(below);
    }
  }
}

export function endsWithBoundary(context: SourceContext, node: TSESTree.Node): boolean {
  const root = goalOf(node);
  const goals = [root];
  for (const goal of goals) {
    walkGoal(context, goal);
    appendAll(goals, goal.parts.flat());
  }
  for (const goal of goals.toReversed()) {
    goal.ends ||= goal.parts.some((elements) => elements.every(({ ends }) => ends));
  }
  return root.ends;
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
