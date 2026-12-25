import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  isBooleanLiteral as untypedIsBooleanLiteral,
  isNot as untypedIsNot,
} from '../../../../../../../shared/logic/terms.mts';
import { chainEnd } from '../../../../../../../shared/traversal.mts';
import { foldTerm, term, type Term } from '../../analysis/logic/term-views.mts';
import { solveFacts } from '../../decided/facts.mts';
import { depthFirst, isIdentifierNamed } from '../../typed/node-views.mts';
import { isOpenCheck } from './answers/flags.mts';
import { bare, isCaught, isNullish, shownText, subtree, type File } from './file-view.mts';
import { factOf, isPartOf, key, not, START, type Fact, type State } from './run/state.mts';

const isBooleanLiteral: (node: Term | undefined) => boolean = untypedIsBooleanLiteral;
const isNot: (node: Term | undefined) => boolean = untypedIsNot;
const MOST_USED = 12;
const LONGEST = 300;
const EQUALITIES = new Set(['==', '===', '!=', '!==']);
const VALUES = new Set<string>([
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.NewExpression,
]);

export type Verdict = 'holds' | 'fails' | 'unknown';
type Question = { readonly file: File; readonly state: State };
type Sides = { readonly left: TSESTree.Node; readonly right: TSESTree.Node };

const UNKNOWN: Verdict = 'unknown';
const TRUE = 'true';
const FALSE = 'false';
const YES_OR_NO = new Set([TRUE, FALSE]);
const BINARY = 'binary';
const VERDICTS = new Map<unknown, Verdict>([
  [TRUE, 'holds'],
  [FALSE, 'fails'],
]);

function literal(value: string): Term {
  return term('literal', value);
}

function atom(text: string): Term {
  return term('name', text);
}

function isLiteral(node: TSESTree.Node): node is TSESTree.Literal {
  return node.type === AST_NODE_TYPES.Literal;
}

function isCount(shown: string): boolean {
  return shown.endsWith('.length') || shown.endsWith('.size');
}

function isEnumMember(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    /^[A-Z]/u.test(node.object.type === AST_NODE_TYPES.Identifier ? node.object.name : '')
  );
}

function literalTerm(file: File, node: TSESTree.Literal): Term {
  const shown = shownText(file, node);
  return literal(/^\d/u.test(shown) ? shown : `"${String(node.value)}"`);
}

function constant(file: File, node: TSESTree.Node): Term | undefined {
  if (isLiteral(node)) {
    return literalTerm(file, node);
  }
  return isEnumMember(node) ? literal(`"#${shownText(file, node)}"`) : undefined;
}

function isMissing(text: string, state: State): boolean {
  return [...state.missing].some((name) => isPartOf(text, name));
}

function isYesOrNo(file: File, node: TSESTree.Node): boolean {
  return isLiteral(node) && YES_OR_NO.has(shownText(file, node));
}

function valueEquality({ left, right }: Sides, { file, state }: Question): Term {
  const shown = shownText(file, left);
  const value = constant(file, right);
  if (value === undefined) {
    return atom([shown, shownText(file, right)].toSorted().join('==='));
  }
  if (isMissing(shown, state)) {
    return literal(FALSE);
  }
  return value.value === '0' && isCount(shown)
    ? not(atom(shown))
    : term(BINARY, '===', [atom(shown), value]);
}

function equality(sides: Sides, question: Question): Term {
  const { file, state } = question;
  if (isNullish(sides.right)) {
    return not(conditionTerm(file, sides.left, state));
  }
  if (!isYesOrNo(file, sides.right)) {
    return valueEquality(sides, question);
  }
  const held = conditionTerm(file, sides.left, state);
  return shownText(file, sides.right) === TRUE ? held : not(held);
}

function compared(left: TSESTree.Node, right: TSESTree.Node, question: Question): Term {
  const sides = { left: bare(left), right: bare(right) };
  const isPlain =
    isLiteral(sides.left) ||
    isNullish(sides.left) ||
    (isEnumMember(sides.left) && !isLiteral(sides.right));
  return equality(isPlain ? { left: sides.right, right: sides.left } : sides, question);
}

function sideTerm(file: File, node: TSESTree.Node): Term {
  return isLiteral(node) ? literalTerm(file, node) : atom(shownText(file, node));
}

function countTerm(above: string, below: string, isEqual: boolean): Term | undefined {
  if (isCount(above) && below === (isEqual ? '1' : '0')) {
    return atom(above);
  }
  return isCount(below) && above === (isEqual ? '0' : '1') ? not(atom(below)) : undefined;
}

function relation({ left, right }: Sides, isEqual: boolean, { file, state }: Question): Term {
  const above = shownText(file, left);
  const below = shownText(file, right);
  if (isMissing(above, state) || isMissing(below, state)) {
    return literal(FALSE);
  }
  if (isLiteral(left) || isLiteral(right)) {
    const sides = [sideTerm(file, left), sideTerm(file, right)];
    return countTerm(above, below, isEqual) ?? term(BINARY, isEqual ? '>=' : '>', sides);
  }
  return isEqual ? not(atom(`${below}>${above}`)) : atom(`${above}>${below}`);
}

function binary(node: TSESTree.BinaryExpression, question: Question): Term | undefined {
  const sides = { left: bare(node.left), right: bare(node.right) };
  if (EQUALITIES.has(node.operator)) {
    const equal = compared(node.left, node.right, question);
    return node.operator.startsWith('!') ? not(equal) : equal;
  }
  if (node.operator === '>' || node.operator === '>=') {
    return relation(sides, node.operator === '>=', question);
  }
  return node.operator === '<' || node.operator === '<='
    ? not(relation(sides, node.operator === '<', question))
    : undefined;
}

function plainTerm(node: TSESTree.Node, { file, state }: Question): Term | undefined {
  if (isYesOrNo(file, node)) {
    return literal(shownText(file, node));
  }
  if (state.stage === 'answered' && isOpenCheck(file, node)) {
    return literal(TRUE);
  }
  return isNullish(node) || isMissing(shownText(file, node), state) ? literal(FALSE) : undefined;
}

function builtTerm(node: TSESTree.Node, question: Question): Term | undefined {
  const { file, state } = question;
  if (node.type === AST_NODE_TYPES.UnaryExpression && node.operator === '!') {
    return not(conditionTerm(file, node.argument, state));
  }
  if (node.type === AST_NODE_TYPES.LogicalExpression && node.operator !== '??') {
    const sides = [node.left, node.right].map((side) => conditionTerm(file, side, state));
    return term('logical', node.operator, sides);
  }
  if (node.type === AST_NODE_TYPES.BinaryExpression) {
    return binary(node, question);
  }
  if (node.type === AST_NODE_TYPES.CallExpression && isIdentifierNamed(node.callee, 'Boolean')) {
    return node.arguments.map((value) => conditionTerm(file, value, state)).at(0);
  }
  return plainTerm(node, question);
}

function conditionTerm(file: File, condition: TSESTree.Node, state: State): Term {
  const node = bare(condition);
  return builtTerm(node, { file, state }) ?? atom(shownText(file, node));
}

export function readsOf(file: File, root: TSESTree.Node): ReadonlySet<string> {
  const reads = subtree(root).filter((node) => {
    const isRead =
      node.type === AST_NODE_TYPES.Identifier || node.type === AST_NODE_TYPES.MemberExpression;
    const { parent } = node;
    const isObject = parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === node;
    return isRead && (node === root || !isObject);
  });
  return new Set(reads.map((node) => shownText(file, node)));
}

export function conditionFact(
  file: File,
  condition: TSESTree.Node,
  { holds, state }: { readonly holds: boolean; readonly state: State },
): Fact {
  const built = conditionTerm(file, condition, state);
  return factOf(holds ? built : not(built), readsOf(file, condition));
}

export function matchFact(file: File, { left, right }: Sides, state: State): Fact {
  const reads = new Set([...readsOf(file, left), ...readsOf(file, right)]);
  return factOf(compared(left, right, { file, state }), reads);
}

function hasBooleanLiteral(query: Term): boolean {
  return foldTerm<boolean>(query, (node, below) => isBooleanLiteral(node) || below.some(Boolean));
}

function askSolver(facts: readonly Fact[], query: Term): Verdict {
  const terms = facts.map((fact) => fact.term);
  const answer = solveFacts(terms, query);
  return VERDICTS.get(answer) ?? UNKNOWN;
}

export function settledBy(file: File, query: Fact, state: State): Verdict {
  const known = state.facts
    .filter(({ reads }) => [...reads].some((read) => query.reads.has(read)))
    .slice(-MOST_USED);
  if (known.length === 0 && !hasBooleanLiteral(query.term)) {
    return UNKNOWN;
  }
  const question = [...known.map(({ id }) => id), query.id].join('\n');
  const verdict = file.verdicts.get(question) ?? askSolver(known, query.term);
  file.verdicts.set(question, verdict);
  return verdict;
}

export function verdictOf(file: File, condition: TSESTree.Node, state: State): Verdict {
  const [start, end] = condition.range;
  return end - start > LONGEST
    ? UNKNOWN
    : settledBy(file, conditionFact(file, condition, { holds: true, state }), state);
}

export function countVerdict(
  file: File,
  { shown, count }: { readonly shown: string; readonly count: string },
  state: State,
): Verdict {
  const counted = `${shown}${count}`;
  const filled = term('logical', '&&', [atom(shown), atom(counted)]);
  return settledBy(file, factOf(filled, new Set([shown, counted])), state);
}

export function heldFact(file: File, target: TSESTree.Node): Fact {
  const shown = shownText(file, target);
  return factOf(atom(shown), new Set([shown]));
}

function assignedTerm(
  file: File,
  shown: string,
  value: TSESTree.Node | undefined,
): Term | undefined {
  if (value === undefined || isNullish(value)) {
    return not(atom(shown));
  }
  if (VALUES.has(value.type) || isCaught(file, value)) {
    return atom(shown);
  }
  if (!isLiteral(value)) {
    return undefined;
  }
  if (typeof value.value === 'boolean') {
    return value.value ? atom(shown) : not(atom(shown));
  }
  return term(BINARY, '===', [atom(shown), literalTerm(file, value)]);
}

export function assignedFact(
  file: File,
  target: TSESTree.Node,
  value: TSESTree.Node | undefined,
): Fact | undefined {
  const shown = shownText(file, target);
  const built = assignedTerm(file, shown, value && bare(value));
  return built === undefined ? undefined : factOf(built, new Set([shown]));
}

export function repeats(file: File, returned: TSESTree.Node, test: TSESTree.Node): boolean {
  const wanted = chainEnd(conditionTerm(file, returned, START), (root) =>
    isNot(root) ? root.children[0] : undefined,
  );
  if (wanted.kind === 'literal') {
    return false;
  }
  const tested = depthFirst(conditionTerm(file, test, START), (node: Term) => node.children);
  return [...tested].some((node) => key(node) === key(wanted));
}
