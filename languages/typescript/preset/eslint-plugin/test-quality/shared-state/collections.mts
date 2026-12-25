import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  referencesOf,
  isFunctionNode,
  resolveFunction,
  type SourceContext,
} from '../../rules/analysis/constant-resolution.mts';
import { memberName } from '../../rules/analysis/test-code-analysis.mts';
import { depthFirst, isNode, nameOf, objectChildren } from '../../rules/typed/node-views.mts';
import { enclosingFunction, testCallback } from '../test-calls.mts';
import {
  assignsInto,
  discarded,
  empties,
  emptiesWhole,
  inFinally,
  memoizes,
  mutates,
  propertyOf,
  setsProperty,
  useOf,
  type Kind,
  type Use,
} from './uses.mts';

const RESET_HOOKS = new Set(['beforeEach', 'afterEach']);
const LAST_HOOKS = new Set(['beforeAll', 'afterAll']);
const MAX_DEPTH = 4;

type Place = TSESTree.Node | 'reset-hook' | 'elsewhere';

interface Callbacks {
  readonly tests: Set<TSESTree.Node>;
  readonly resetHooks: Set<TSESTree.Node>;
  readonly lastHooks: Set<TSESTree.Node>;
}

interface Scan {
  readonly context: Parameters<typeof testCallback>[0] & SourceContext;
  readonly callbacks: Callbacks;
}

const CASTS = new Set<AST_NODE_TYPES>([
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSNonNullExpression,
]);

function uncast(node: TSESTree.Node): TSESTree.Node {
  return CASTS.has(node.type) && 'expression' in node && typeof node.expression === 'object'
    ? uncast(node.expression as TSESTree.Node)
    : node;
}

function kindOf(value: TSESTree.Node): Kind | undefined {
  const init = uncast(value);
  if (init.type === AST_NODE_TYPES.ArrayExpression) {
    return 'Array';
  }
  if (init.type === AST_NODE_TYPES.ObjectExpression) {
    return 'Object';
  }
  const name = init.type === AST_NODE_TYPES.NewExpression ? nameOf(init.callee) : undefined;
  return name === 'Array' || name === 'Map' || name === 'Set' ? name : undefined;
}

function hookName(callee: TSESTree.Node): string | undefined {
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : memberName(callee);
}

function addCallbacks(scan: Scan, call: TSESTree.CallExpression): void {
  const test = testCallback(scan.context, call);
  if (test !== undefined) {
    scan.callbacks.tests.add(test);
    return;
  }
  const name = hookName(call.callee) ?? '';
  const hooks = call.arguments
    .map((argument) =>
      isFunctionNode(argument) ? argument : resolveFunction(scan.context, argument),
    )
    .filter((hook) => hook !== undefined);
  for (const hook of hooks) {
    if (RESET_HOOKS.has(name)) {
      scan.callbacks.resetHooks.add(hook);
    } else if (LAST_HOOKS.has(name)) {
      scan.callbacks.lastHooks.add(hook);
    }
  }
}

function declaredName(fn: TSESTree.Node): TSESTree.Identifier | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id ?? undefined;
  }
  const { parent } = fn;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id
    : undefined;
}

function referencesTo(scan: Scan, id: TSESTree.Identifier): TSESTree.Node[] {
  return referencesOf(scan.context, id, id.name)
    .filter((reference) => reference.isRead())
    .map((reference) => reference.identifier);
}

function placeOf(callbacks: Callbacks, fn: TSESTree.Node): Place | undefined {
  if (callbacks.tests.has(fn)) {
    return fn;
  }
  if (callbacks.resetHooks.has(fn)) {
    return 'reset-hook';
  }
  return callbacks.lastHooks.has(fn) ? 'elsewhere' : undefined;
}

interface Placed {
  readonly place: Place;
  readonly position: number;
}

function places(scan: Scan, node: TSESTree.Node, depth = 0): Placed[] {
  for (let fn = enclosingFunction(node); fn !== undefined; fn = enclosingFunction(fn)) {
    const place = placeOf(scan.callbacks, fn);
    if (place !== undefined) {
      return [{ place, position: node.range[0] }];
    }
    const id = declaredName(fn);
    if (id !== undefined && findVariable(scan.context, id, id.name) !== undefined) {
      return depth < MAX_DEPTH
        ? referencesTo(scan, id).flatMap((reference) => places(scan, reference, depth + 1))
        : [];
    }
  }
  return [{ place: 'elsewhere', position: node.range[0] }];
}

interface Step {
  readonly test: Place;
  readonly order: readonly [number, number];
  readonly use: Use;
  readonly property: string | undefined;
  readonly changes: boolean;
  readonly whole: boolean;
  readonly last: boolean;
}

interface Tests {
  readonly changing: Set<Place>;
  readonly reading: Set<Place>;
  readonly used: Set<Place>;
  readonly ownStart: Set<Place>;
  readonly cleaned: Set<Place>;
  readonly touched: Map<Place, Set<string>>;
  readonly setFirst: Map<Place, Set<string>>;
}

function setsItself(tests: Tests, { test, use, property }: Step): boolean {
  if (property === undefined) {
    return false;
  }
  const touched = tests.touched.get(test) ?? new Set<string>();
  const own = tests.setFirst.get(test) ?? new Set<string>();
  if (!touched.has(property) && setsProperty(use)) {
    own.add(property);
  }
  tests.touched.set(test, touched.add(property));
  tests.setFirst.set(test, own);
  return own.has(property);
}

function recordEmptying(tests: Tests, { test, last }: Step): void {
  if (!tests.used.has(test)) {
    tests.ownStart.add(test);
  }
  if (last) {
    tests.cleaned.add(test);
  }
}

function record(tests: Tests, step: Step): void {
  const { test } = step;
  if (step.whole) {
    recordEmptying(tests, step);
  }
  tests.used.add(test);
  if (step.changes) {
    tests.changing.add(test);
  }
  if (!setsItself(tests, step) && (!step.changes || !discarded(step.use))) {
    tests.reading.add(test);
  }
}

function depends(steps: readonly Step[]): boolean {
  const tests: Tests = {
    changing: new Set(),
    reading: new Set(),
    used: new Set(),
    ownStart: new Set(),
    cleaned: new Set(),
    touched: new Map(),
    setFirst: new Map(),
  };
  for (const step of steps.toSorted((a, b) => a.order[0] - b.order[0] || a.order[1] - b.order[1])) {
    record(tests, step);
  }
  return [...tests.changing]
    .filter((changer) => !tests.cleaned.has(changer))
    .some((changer) =>
      [...tests.reading].some((reader) => reader !== changer && !tests.ownStart.has(reader)),
    );
}

function resets(at: readonly Placed[], assigned: boolean, emptied: boolean, use: Use): boolean {
  const hooked = at.some(({ place }) => place === 'reset-hook');
  return hooked && (assigned || (emptied && empties(use)));
}

function stepsOf(scan: Scan, kind: Kind, reference: TSESTree.Node): Step[] | 'reset' {
  const use = useOf(reference);
  const assigned = assignsInto(reference);
  const changes = assigned || (mutates(kind, use) && !memoizes(reference, use));
  const emptied = changes && !assigned;
  const at = places(scan, reference);
  if (resets(at, assigned, emptied, use)) {
    return 'reset';
  }
  const step = {
    use,
    changes,
    property: propertyOf(reference),
    whole: emptied && emptiesWhole(use),
    last: inFinally(reference),
  };
  return at.flatMap(({ place, position }) =>
    typeof place === 'string'
      ? []
      : [{ ...step, test: place, order: [position, reference.range[0]] as const }],
  );
}

function shared(scan: Scan, id: TSESTree.Identifier, kind: Kind): boolean {
  const steps: Step[] = [];
  for (const reference of referencesTo(scan, id)) {
    const found = stepsOf(scan, kind, reference);
    if (found === 'reset') {
      return false;
    }
    steps.push(...found);
  }
  return depends(steps);
}

export function sharedConstants(
  context: Scan['context'],
  declarators: readonly TSESTree.VariableDeclarator[],
): { readonly node: TSESTree.VariableDeclarator; readonly name: string }[] {
  const scan: Scan = {
    context,
    callbacks: { tests: new Set(), resetHooks: new Set(), lastHooks: new Set() },
  };
  for (const node of depthFirst<object>(context.sourceCode.ast, objectChildren)) {
    if (isNode(node) && node.type === AST_NODE_TYPES.CallExpression) {
      addCallbacks(scan, node);
    }
  }
  return declarators.flatMap((node) => {
    const kind = node.init === null ? undefined : kindOf(node.init);
    const { id } = node;
    return kind !== undefined && id.type === AST_NODE_TYPES.Identifier && shared(scan, id, kind)
      ? [{ node, name: id.name }]
      : [];
  });
}
