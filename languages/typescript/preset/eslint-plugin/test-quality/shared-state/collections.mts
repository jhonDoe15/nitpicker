import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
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

function kindOf(init: TSESTree.Node): Kind | undefined {
  if (
    init.type === AST_NODE_TYPES.TSAsExpression ||
    init.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    init.type === AST_NODE_TYPES.TSNonNullExpression
  ) {
    return kindOf(init.expression);
  }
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
  return (findVariable(scan.context, id, id.name)?.references ?? [])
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

function record(tests: Tests, step: Step): void {
  const { test } = step;
  if (!tests.used.has(test) && step.whole) {
    tests.ownStart.add(test);
  }
  tests.used.add(test);
  if (step.whole && step.last) {
    tests.cleaned.add(test);
  }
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

function shared(scan: Scan, id: TSESTree.Identifier, kind: Kind): boolean {
  const steps: Step[] = [];
  for (const reference of referencesTo(scan, id)) {
    const use = useOf(reference);
    const assigned = assignsInto(reference);
    const changes = assigned || (mutates(kind, use) && !memoizes(reference, use));
    const emptied = changes && !assigned;
    const at = places(scan, reference);
    const hooked = at.some(({ place }) => place === 'reset-hook');
    if (hooked && (assigned || (emptied && empties(use)))) {
      return false;
    }
    const step = {
      use,
      changes,
      property: propertyOf(reference),
      whole: emptied && emptiesWhole(use),
      last: inFinally(reference),
    };
    for (const { place, position } of at) {
      if (typeof place !== 'string') {
        steps.push({ ...step, test: place, order: [position, reference.range[0]] });
      }
    }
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
