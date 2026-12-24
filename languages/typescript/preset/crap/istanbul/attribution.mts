import type {
  BranchUnit,
  FileCoverage,
  FunctionDescriptor,
  FunctionEntry,
  MethodCoverage,
  Span,
  StatementUnit,
} from '../crap-types.mts';
import { computeMethodCoverage, unavailableMethodCoverage } from './metrics.mts';
import {
  MAX_COLUMN,
  spanContains,
  spanContainsPosition,
  spansEqual,
  spansOverlap,
  spansShareBoundaryLines,
} from './spans.mts';

type Method = Pick<
  FunctionDescriptor,
  'bodySpan' | 'startLine' | 'functionName' | 'expectsStatementCoverage' | 'expectsBranchCoverage'
>;

type Outcome = FunctionEntry | typeof AMBIGUOUS | undefined;

type Attributable<M extends Method> = {
  readonly method: M;
  readonly span: Span;
  readonly fnMapConflict: boolean;
  readonly statements: StatementUnit[];
  readonly branches: BranchUnit[];
};

export type AttributedCoverage<M> = { readonly method: M; readonly coverage: MethodCoverage };

const AMBIGUOUS = Symbol('ambiguous');

function normalizedForFnMap(span: Span): Span {
  return span.endLine <= span.startLine
    ? span
    : {
        startLine: span.startLine,
        startColumn: span.startColumn,
        endLine: span.endLine - 1,
        endColumn: MAX_COLUMN,
      };
}

function uniqueOutcome(matches: readonly FunctionEntry[]): Outcome {
  if (matches.length === 1) {
    return matches[0];
  }
  return matches.length > 1 ? AMBIGUOUS : undefined;
}

function matchByCandidateSpans(methodSpan: Span, functions: readonly FunctionEntry[]): Outcome {
  const normalized = normalizedForFnMap(methodSpan);
  const candidates = spansEqual(methodSpan, normalized) ? [methodSpan] : [methodSpan, normalized];
  for (const candidate of candidates) {
    const exact = uniqueOutcome(functions.filter((entry) => spansEqual(entry.span, candidate)));
    if (exact !== undefined) {
      return exact;
    }
    const aligned = uniqueOutcome(
      functions.filter(
        (entry) =>
          spansShareBoundaryLines(entry.span, candidate) && spansOverlap(entry.span, candidate),
      ),
    );
    if (aligned !== undefined) {
      return aligned;
    }
  }
  return undefined;
}

function matchByContainingSpan(methodSpan: Span, functions: readonly FunctionEntry[]): Outcome {
  const normalized = normalizedForFnMap(methodSpan);
  return uniqueOutcome(functions.filter((entry) => spanContains(entry.span, normalized)));
}

function declaresMethod(entry: FunctionEntry, method: Method): boolean {
  const declarationLine = entry.declarationStart?.line ?? entry.span.startLine;
  return (
    declarationLine === method.startLine &&
    (!entry.name || entry.name.startsWith('(') || entry.name === method.functionName)
  );
}

function matchByDeclaration(method: Method, functions: readonly FunctionEntry[]): Outcome {
  return uniqueOutcome(functions.filter((entry) => declaresMethod(entry, method)));
}

function matchFunctionCoverage(method: Method, functions: readonly FunctionEntry[]): Outcome {
  const strategies = [
    () => matchByCandidateSpans(method.bodySpan, functions),
    () => matchByContainingSpan(method.bodySpan, functions),
    () => matchByDeclaration(method, functions),
  ];
  for (const strategy of strategies) {
    const outcome = strategy();
    if (outcome !== undefined) {
      return outcome;
    }
  }
  return undefined;
}

function attributableMethods<M extends Method>(
  methods: readonly M[],
  functions: readonly FunctionEntry[],
): Attributable<M>[] {
  return methods.map((method) => {
    const matched = matchFunctionCoverage(method, functions);
    const span = matched === AMBIGUOUS ? undefined : matched?.span;
    return {
      method,
      span: span ?? method.bodySpan,
      fnMapConflict: matched === AMBIGUOUS,
      statements: [],
      branches: [],
    };
  });
}

function isCandidate(owner: Attributable<Method>, span: Span): boolean {
  return (
    !owner.fnMapConflict &&
    (spanContains(owner.span, span) ||
      spanContainsPosition(owner.span, span.startLine, span.startColumn))
  );
}

function owningMethod<M extends Method>(
  owners: readonly Attributable<M>[],
  span: Span,
): Attributable<M> | undefined {
  return owners
    .filter((owner) => isCandidate(owner, span))
    .reduce<Attributable<M> | undefined>(
      (best, current) =>
        best === undefined || spanContains(best.span, current.span) ? current : best,
      undefined,
    );
}

export function coverageForMethods<M extends Method>(
  methods: readonly M[],
  fileCoverage: FileCoverage | undefined,
  fileUnknownReason: string | undefined,
): AttributedCoverage<M>[] {
  if (!fileCoverage) {
    return methods.map((method) => ({
      method,
      coverage: unavailableMethodCoverage(method, fileUnknownReason),
    }));
  }
  const owners = attributableMethods(methods, fileCoverage.functions);
  for (const statement of fileCoverage.statements) {
    owningMethod(owners, statement.span)?.statements.push(statement);
  }
  for (const branch of fileCoverage.branches) {
    owningMethod(owners, branch.span)?.branches.push(branch);
  }
  return owners.map(({ method, fnMapConflict, statements, branches }) => ({
    method,
    coverage: fnMapConflict
      ? unavailableMethodCoverage(method, 'fnmap_conflict')
      : computeMethodCoverage(method, statements, branches),
  }));
}
