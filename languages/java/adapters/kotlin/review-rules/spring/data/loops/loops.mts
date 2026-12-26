import { WRITE_VERB } from '../../transactions/writes.mts';
import { report, symbolOf } from '../../spring-scopes.mts';
import { BATCH_WRITES, STANDARD_WRITES } from '../../types/data-types.mts';
import { saveInLoopHelpers } from './saves-in-loop.mts';
import { loopVariable, oneElement, oneElementSource, queryUpdate } from './updates.mts';
import {
  ITERATING,
  PASS_THROUGH,
  elementIsCollection,
  entityWrite,
  hostOf,
  inLoop,
  isCollection,
  loopFrames,
  referencesInLoops,
  repositoryReceiver,
} from './loop-scopes.mts';
import type {
  InvocationFact,
  LocalFact,
  Reported,
  SpringView,
} from '../../typed/spring-shapes.mts';

const MUTATORS = /^(?:add|plus|put|set|remove|retain|clear)/u;
const EMPTY_FACTORIES = new Set([
  'mutableListOf',
  'mutableSetOf',
  'arrayListOf',
  'hashSetOf',
  'linkedSetOf',
  'ArrayList',
  'HashSet',
  'LinkedHashSet',
]);
const ADDERS = new Set(['add', 'plusAssign']);
const READ = /^(?:find|get|read|count|exists|query|stream|search|load|fetch|list|is|has)/u;
const SCOPE_FUNCTIONS = new Set([
  'apply',
  'let',
  'run',
  'also',
  'with',
  'takeIf',
  'takeUnless',
  'toString',
  'equals',
  'hashCode',
]);
const IGNORED_RESULTS = new Set<string | undefined>([
  ...ITERATING,
  'apply',
  'also',
  'executeWithoutResult',
]);
const RESULT_DEPTH = 6;
const NOTHING = /^(?:Unit|Void|Nothing)\??$/u;

function site(rule: string, view: SpringView, invocation: InvocationFact): Reported {
  return report(rule, invocation, symbolOf(view, invocation.scope, invocation.name));
}

function saveInLoop(view: SpringView): Reported[] {
  const calls = view.file.invocations.filter(
    (invocation) =>
      invocation.reference !== true &&
      entityWrite(view, invocation) &&
      inLoop(view, invocation.scope),
  );
  const referenced = referencesInLoops(view).filter((invocation) => entityWrite(view, invocation));
  return [...calls, ...referenced].map((invocation) =>
    site('SpringDataNoSaveInLoop', view, invocation),
  );
}

function mutations(view: SpringView, local: LocalFact): InvocationFact[] {
  return view.file.invocations.filter(
    (entry) =>
      ((entry.assign === true && entry.name === local.name) ||
        (entry.receiver === local.name && MUTATORS.test(entry.name))) &&
      view.chain(entry.scope).some(({ id }) => id === local.scope),
  );
}

function singleRow(view: SpringView, invocation: InvocationFact, change: InvocationFact): boolean {
  const [value, ...rest] = change.arguments;
  return (
    ADDERS.has(change.name) &&
    change.scope === invocation.scope &&
    value !== undefined &&
    rest.length === 0 &&
    !value.spread &&
    !isCollection(view, change.scope, value.text) &&
    (loopVariable(view, change, value.text) || view.typeOf(change.scope, value.text) !== undefined)
  );
}

function oneElementLocal(view: SpringView, invocation: InvocationFact, text: string): boolean {
  const frames = view.chain(invocation.scope);
  const last = loopFrames(view, invocation.scope).at(-1);
  const loop = last === undefined ? -1 : frames.indexOf(last);
  const inner = new Set(frames.slice(0, loop + 1).map(({ id }) => id));
  const local = (view.file.locals ?? []).findLast(
    (entry) => entry.name === text && inner.has(entry.scope),
  );
  const initializer = view.file.invocations.find(
    (entry) =>
      local !== undefined &&
      entry.assignedTo === local.name &&
      entry.scope === local.scope &&
      entry.line === local.line &&
      entry.after === undefined,
  );
  if (initializer === undefined || local === undefined) {
    return false;
  }
  const changes = mutations(view, local);
  const empty =
    initializer.receiver === undefined &&
    initializer.arguments.length === 0 &&
    EMPTY_FACTORIES.has(initializer.name);
  return changes.length === 0
    ? oneElementSource(view, initializer)
    : empty &&
        changes.length === 1 &&
        changes[0] !== undefined &&
        singleRow(view, invocation, changes[0]);
}

function batchesOne(view: SpringView, invocation: InvocationFact): boolean {
  const [only, ...rest] = invocation.arguments;
  return (
    only !== undefined &&
    rest.length === 0 &&
    (oneElement(only.text) || oneElementLocal(view, invocation, only.text.trim()))
  );
}

function batchOfOne(view: SpringView): Reported[] {
  return view.file.invocations
    .filter(
      (invocation) =>
        BATCH_WRITES.has(invocation.name) &&
        batchesOne(view, invocation) &&
        repositoryReceiver(view, invocation) &&
        inLoop(view, invocation.scope),
    )
    .map((invocation) => site('SpringDataBatchOfOne', view, invocation));
}

function rowWrite(view: SpringView, invocation: InvocationFact): boolean {
  return (
    !STANDARD_WRITES.has(invocation.name) &&
    !SCOPE_FUNCTIONS.has(invocation.name) &&
    !READ.test(invocation.name) &&
    repositoryReceiver(view, invocation) &&
    !setBased(view, invocation)
  );
}

function setBased(view: SpringView, invocation: InvocationFact): boolean {
  const collections = invocation.arguments.map(
    ({ text }) => isCollection(view, invocation.scope, text) && !oneElement(text),
  );
  return (
    collections[0] === true ||
    (collections.includes(true) &&
      !invocation.arguments.some(
        ({ text }, index) => !collections[index] && loopVariable(view, invocation, text),
      ))
  );
}

function returnsNothing(view: SpringView, invocation: InvocationFact): boolean {
  const type = view.typeOf(invocation.scope, invocation.receiver);
  const fn = type === undefined ? undefined : view.projectFunctions(type, invocation.name)[0];
  return fn !== undefined && NOTHING.test(fn.returnType ?? 'Unit');
}

function dropped(invocation: InvocationFact): boolean {
  return invocation.statement === true || invocation.branch === true;
}

function discarded(view: SpringView, invocation: InvocationFact): boolean {
  if (
    !dropped(invocation) ||
    (invocation.after !== undefined && !returnsNothing(view, invocation))
  ) {
    return false;
  }
  const calls = [invocation];
  for (const call of calls) {
    const [frame] = view.chain(call.scope);
    if (call.result !== true || frame === undefined || IGNORED_RESULTS.has(frame.host)) {
      return true;
    }
    const host = hostOf(view, frame);
    if (host === undefined || calls.length > RESULT_DEPTH) {
      return true;
    }
    if (!dropped(host)) {
      return false;
    }
    calls.push(host);
  }
  return true;
}

function rowWritesInLoop(view: SpringView): Reported[] {
  const calls = view.file.invocations.filter(
    (invocation) =>
      invocation.reference !== true &&
      inLoop(view, invocation.scope) &&
      ((rowWrite(view, invocation) &&
        (discarded(view, invocation) || WRITE_VERB.test(invocation.name))) ||
        queryUpdate(view, invocation)),
  );
  const referenced = referencesInLoops(view).filter(
    (invocation) =>
      (ITERATING.has(invocation.host) ||
        (PASS_THROUGH.has(invocation.host) && discarded(view, invocation))) &&
      !elementIsCollection(view, invocation.scope, invocation.iterated) &&
      rowWrite(view, invocation),
  );
  return [...calls, ...referenced].map((invocation) =>
    site('SpringDataRowWriteInLoop', view, invocation),
  );
}

export const LOOP_RULES = [saveInLoop, batchOfOne, rowWritesInLoop, saveInLoopHelpers];
