import { sharedRouteRule } from '../../../../shared/exceptions/routes.mts';
import { FUNCTION_EXCEPTION_RULES } from '../../../../shared/policy.mts';
import { applyFindingExceptions } from '../../../../shared/exceptions/finding-exceptions.mts';
import { findingPaths } from '../../../../shared/exceptions/matching.mts';
import { globMatcher } from '../../../../shared/paths/glob.mts';
import type { MatchedFinding } from '../../../../shared/exceptions/matching.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import { RUFF_SELECTOR } from '../../catalog/rules/python-rule-ids.mts';

export type ExceptionEntry = {
  readonly rule: string;
  readonly paths: readonly string[];
  readonly function?: string;
  readonly name?: string;
  readonly [field: string]: unknown;
};

function covers(rule: string, finding: MatchedFinding): boolean {
  return (
    rule === finding.rule ||
    (finding.tool === 'ruff' && RUFF_SELECTOR.test(rule) && finding.rule.startsWith(rule))
  );
}

function narrowed({ function: functionName, name }: ExceptionEntry): boolean {
  return functionName !== undefined || name !== undefined;
}

export function pythonRouteRule(finding: IngestedFinding): string | undefined {
  return FUNCTION_EXCEPTION_RULES.includes(finding.rule) ? sharedRouteRule(finding) : undefined;
}

export function applyPythonExceptions<T extends MatchedFinding>(
  findings: readonly T[],
  exceptions: readonly ExceptionEntry[] = [],
): readonly T[] {
  const lifted = exceptions
    .filter((entry) => !narrowed(entry))
    .map(({ rule, paths }) => ({
      rule,
      matchers: paths.map((glob: string) => globMatcher(glob)),
    }));
  return applyFindingExceptions(
    findings.filter(
      (finding) =>
        !lifted.some(
          ({ rule, matchers }) =>
            covers(rule, finding) &&
            matchers.some((matcher) => findingPaths(finding).some((file) => matcher.test(file))),
        ),
    ),
    exceptions.filter(narrowed),
  );
}
