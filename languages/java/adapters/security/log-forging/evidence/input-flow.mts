import { captured, lookup } from './captures.mts';
import { inputParameters, isFunctionalBinding } from './input-kinds.mts';
import {
  closeOf,
  declarationHolding,
  splitTopLevel,
  type CallSite,
  type Declaration,
  type SourceView,
} from './method-headers.mts';

type Flow = { readonly target: string; readonly from: readonly string[] };
export type FileInputs = ReadonlyMap<Declaration, ReadonlySet<string>>;

const NAME_USE = /(?<![\w$.])([A-Za-z_$][\w$]*)(?![\w$]|\s*\()/gu;
const TEMPLATE = /\$\{?\s*([A-Za-z_]\w*)/gu;
const ASSIGNMENT = /(?<![\w$.])([A-Za-z_$][\w$]*)\s*(?::[^=;\n]*)?\+?=(?![=>])([^;\n]*)/gu;
const FOR_EACH = /\bfor\s*\(([^():;]*?)(?::|\bin\b)([^)]*)\)/gu;
const LAMBDA_PARAMETERS =
  /(?:\(([^()]*)\)|([A-Za-z_$][\w$]*))\s*->|\{\s*([A-Za-z_$][\w$]*(?:\s*,\s*[A-Za-z_$][\w$]*)*)\s*->/gu;
const IDENTIFIER = /[A-Za-z_$][\w$]*/gu;
const FLOW_ROUNDS = 3;
const HOP_ROUNDS = 2;

export function namesIn(view: SourceView, [start, end]: readonly [number, number]): string[] {
  const code = [...view.clean.slice(start, end).matchAll(NAME_USE)].map((match) =>
    captured(match, 1),
  );
  const templates = [...view.source.slice(start, end).matchAll(TEMPLATE)].map((match) =>
    captured(match, 1),
  );
  return [...code, ...templates];
}

function lambdaParameters(view: SourceView, declaration: Declaration): string[] {
  const body = view.clean.slice(declaration.bodyStart, declaration.bodyEnd);
  return [...body.matchAll(LAMBDA_PARAMETERS)].flatMap((match) =>
    [match[1], match[2], match[3]]
      .filter((group) => group !== undefined)
      .join(',')
      .split(',')
      .flatMap((part) => part.replace(/:.*$/u, '').trim().split(/\s+/u).slice(-1))
      .filter((name) => name !== ''),
  );
}

function flowsOf(view: SourceView, declaration: Declaration): Flow[] {
  const base = declaration.bodyStart;
  const body = view.clean.slice(base, declaration.bodyEnd);
  const assigned = [...body.matchAll(ASSIGNMENT)].map((match) => {
    const end = base + match.index + match[0].length;
    return {
      target: captured(match, 1),
      from: namesIn(view, [end - captured(match, 2).length, end]),
    };
  });
  const iterated = [...body.matchAll(FOR_EACH)].map((match) => {
    const end = base + match.index + match[0].length;
    return {
      target: captured(match, 1).match(IDENTIFIER)?.at(-1) ?? '',
      from: namesIn(view, [end - captured(match, 2).length - 1, end]),
    };
  });
  return [...assigned, ...iterated];
}

function flowRound(names: Set<string>, flows: readonly Flow[]): Set<string> {
  const reached = flows.filter(({ from }) => from.some((name) => names.has(name)));
  return new Set([...names, ...reached.map(({ target }) => target)]);
}

function withFlows(names: Set<string>, flows: readonly Flow[]): Set<string> {
  return Array.from({ length: FLOW_ROUNDS }).reduce<Set<string>>(
    (current) => flowRound(current, flows),
    names,
  );
}

function seeds(view: SourceView, declaration: Declaration): Set<string> {
  const lambdas = isFunctionalBinding(declaration) ? lambdaParameters(view, declaration) : [];
  return new Set([...inputParameters(declaration, view.source), ...lambdas]);
}

function passedPositions(view: SourceView, call: CallSite, inputs: FileInputs): number[] {
  const caller = declarationHolding(view, call.open);
  const names = caller === undefined ? undefined : inputs.get(caller);
  if (names === undefined || names.size === 0) {
    return [];
  }
  const values = splitTopLevel(view.clean.slice(call.open + 1, closeOf(view.clean, call.open)));
  return values.flatMap((value, index) => {
    const used = [...value.matchAll(NAME_USE)].map((match) => captured(match, 1));
    return used.some((name) => names.has(name)) ? [index] : [];
  });
}

function hopRound(
  view: SourceView,
  inputs: Map<Declaration, Set<string>>,
  flows: Map<Declaration, Flow[]>,
): Map<Declaration, Set<string>> {
  for (const call of view.calls) {
    const positions = passedPositions(view, call, inputs);
    const callees = view.declarations.filter((declaration) => declaration.name === call.name);
    const reached = positions.length === 0 ? [] : callees;
    for (const callee of reached) {
      const passed = positions.map((index) => callee.parameters[index]?.name ?? '');
      const names = new Set([...lookup(inputs, callee, new Set<string>()), ...passed]);
      inputs.set(callee, withFlows(names, lookup(flows, callee, [])));
    }
  }
  return inputs;
}

/**
 * For each method of a file, the names that hold text read from a request or a message: input parameters, lambda
 * parameters of functional message beans, locals assigned from those, and parameters that a method of the same
 * file passes such a name to, followed over two calls.
 */
export function fileInputs(view: SourceView): FileInputs {
  const flows = new Map(
    view.declarations.map((declaration) => [declaration, flowsOf(view, declaration)]),
  );
  const inputs = new Map(
    view.declarations.map((declaration) => [
      declaration,
      withFlows(seeds(view, declaration), lookup(flows, declaration, [])),
    ]),
  );
  return Array.from({ length: HOP_ROUNDS }).reduce<Map<Declaration, Set<string>>>(
    (current) => hopRound(view, current, flows),
    inputs,
  );
}
