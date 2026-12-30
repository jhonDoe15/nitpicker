import {
  isBoolean,
  isCount,
  isLine,
  isNonEmpty,
  isProjectPath,
  isRecord,
  isStrings,
  oneOf,
  optional,
  shapeOf,
  shapeProblem,
  type Shape,
  type ShapeProblem,
} from '../../facts/shape/checks.mts';
import { fieldOf, listOf } from '../../../values/readers.mts';

const TYPE_KINDS = ['class', 'data', 'interface', 'module', 'enum'];
const CALLABLE_KINDS = ['function', 'method', 'constructor', 'accessor'];

function isArgumentIndex(value: unknown): boolean {
  return typeof value === 'number' && Number.isInteger(value) && value >= -1;
}

function isGroups(value: unknown): boolean {
  return Array.isArray(value) && value.every(isStrings);
}

function isPlace(value: unknown): boolean {
  return typeof value === 'string' && /^\d+:\d+$/u.test(value);
}

const NESTED = {
  fields: shapeOf({ name: isNonEmpty, mutable: optional(isBoolean), private: optional(isBoolean) }),
  params: shapeOf({
    name: isNonEmpty,
    type: optional(isNonEmpty),
    variadic: optional(isBoolean),
    optional: optional(isBoolean),
    pattern: optional(isBoolean),
  }),
  calls: shapeOf({
    target: isNonEmpty,
    line: isLine,
    receiver: optional(isNonEmpty),
    cleanup: optional(isBoolean),
    branch: optional(isStrings),
    mutation: optional(isNonEmpty),
    run: optional(isNonEmpty),
    statement: optional(isPlace),
  }),
  paramUses: shapeOf({
    param: isCount,
    fields: isStrings,
    forwards: (value: unknown) => Array.isArray(value),
    opaque: optional(isBoolean),
  }),
  forwards: shapeOf({ target: isNonEmpty, position: isCount }),
  decisions: shapeOf({
    subject: isNonEmpty,
    groups: isGroups,
    line: isLine,
    otherwise: optional(isBoolean),
    selects: optional(isBoolean),
  }),
  reads: shapeOf({
    type: isNonEmpty,
    fields: isStrings,
    decided: optional(isStrings),
    line: isLine,
  }),
  forward: shapeOf({
    target: isNonEmpty,
    arguments: (value: unknown) => Array.isArray(value) && value.every(isArgumentIndex),
    returned: isBoolean,
  }),
};

const isList = optional((value: unknown) => Array.isArray(value));

export type DesignList = 'types' | 'callables';

export const DESIGN_SHAPES: Readonly<Record<DesignList, Shape>> = {
  types: shapeOf({
    id: isNonEmpty,
    file: isProjectPath,
    name: isNonEmpty,
    line: isLine,
    kind: oneOf(TYPE_KINDS),
    exported: isBoolean,
    fields: isList,
    supertypes: optional(isStrings),
    cases: optional(isStrings),
    adorned: optional(isBoolean),
    published: optional(isBoolean),
    references: optional(isStrings),
  }),
  callables: shapeOf({
    id: isNonEmpty,
    file: isProjectPath,
    name: isNonEmpty,
    line: isLine,
    kind: oneOf(CALLABLE_KINDS),
    exported: isBoolean,
    packaged: optional(isBoolean),
    owner: optional(isNonEmpty),
    entry: optional(isBoolean),
    published: optional(isBoolean),
    params: isList,
    returns: optional(isNonEmpty),
    generics: optional(isNonEmpty),
    forward: optional(isRecord),
    calls: isList,
    paramUses: isList,
    ownFields: optional(isStrings),
    returnsField: optional(isNonEmpty),
    decisions: isList,
    reads: isList,
    references: optional(isStrings),
    refuses: optional(isBoolean),
  }),
};

type ProblemOf = (item: unknown) => string | undefined;
type NestedList = readonly [string, ProblemOf];

function described(item: unknown, problem: ShapeProblem): string {
  if (problem.field === undefined) {
    return ' must be an object';
  }
  const value = fieldOf(item, problem.field);
  return `.${problem.field} is ${value === undefined ? 'missing' : JSON.stringify(value)}`;
}

function problemIn(shape: Shape): ProblemOf {
  return (item) => {
    const problem = shapeProblem(shape, item);
    return problem === undefined ? undefined : described(item, problem);
  };
}

const OWN_PROBLEM: Readonly<Record<DesignList, ProblemOf>> = {
  types: problemIn(DESIGN_SHAPES.types),
  callables: problemIn(DESIGN_SHAPES.callables),
};

function nestedLists(...fields: (keyof typeof NESTED)[]): NestedList[] {
  return fields.map((field) => [field, problemIn(NESTED[field])]);
}

const NESTED_LISTS: Readonly<Record<DesignList, readonly NestedList[]>> = {
  types: nestedLists('fields'),
  callables: nestedLists('params', 'calls', 'paramUses', 'decisions', 'reads'),
};

function listedProblem(item: unknown, field: string, problemOf: ProblemOf): string | undefined {
  for (const [index, listed] of listOf(fieldOf(item, field)).entries()) {
    const problem = problemOf(listed);
    if (problem !== undefined) {
      return `.${field}[${String(index)}]${problem}`;
    }
  }
  return undefined;
}

const forwardedProblem = problemIn(NESTED.forwards);
const forwardingProblem = problemIn(NESTED.forward);

function forwardsProblem(use: unknown): string | undefined {
  return listedProblem(use, 'forwards', forwardedProblem);
}

function forwardProblem(item: unknown): string | undefined {
  const forward = fieldOf(item, 'forward');
  const problem = forward === undefined ? undefined : forwardingProblem(forward);
  return problem === undefined ? undefined : `.forward${problem}`;
}

function innerProblem(list: DesignList, item: unknown): string | undefined {
  for (const [field, problemOf] of NESTED_LISTS[list]) {
    const problem = listedProblem(item, field, problemOf);
    if (problem !== undefined) {
      return problem;
    }
  }
  return list === 'callables'
    ? (forwardProblem(item) ?? listedProblem(item, 'paramUses', forwardsProblem))
    : undefined;
}

export function designItemProblem(
  list: DesignList,
  item: unknown,
  index: number,
): string | undefined {
  const problem = OWN_PROBLEM[list](item) ?? innerProblem(list, item);
  return problem === undefined ? undefined : `facts.${list}[${String(index)}]${problem}`;
}
