import { globMatcher as untypedGlobMatcher } from '../../../../../shared/paths/glob.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { fieldOf, textOf, textsOf } from '../../../../../shared/values/readers.mts';
import { unusedRuleIds, withUnusedRules } from './directive-messages.mts';
import {
  INLINE_CONFIG_DISABLED as INLINE_DISABLED_RULE,
  UNUSED_DIRECTIVE_RULES,
} from '../messages/non-rule-diagnostics.mts';

import { addToGroup } from '../../../../../shared/lists/lists.mts';

const globMatcher: (glob: string) => { test(file: string): boolean } = untypedGlobMatcher;
const PREFERRED_REPORTER = 'eslint-lint';

type Globs = { readonly include: readonly string[]; readonly exclude: readonly string[] };
type Report = { readonly findings: readonly Finding[] };
type Scope = Globs & { readonly report: Report };
type Reports = ReadonlyMap<string, Report>;
type Run = { readonly reports: Reports };
type Reporter = { readonly name: string; readonly finding: Finding };

function lintsFile(scope: Globs, file: string) {
  return (
    scope.include.some((glob) => globMatcher(glob).test(file)) &&
    !scope.exclude.some((glob) => globMatcher(glob).test(file))
  );
}

function scopeOf(globs: unknown): Globs {
  return {
    include: textsOf(fieldOf(globs, 'include')),
    exclude: textsOf(fieldOf(globs, 'exclude')),
  };
}

function lintScopes(
  analyzers: readonly unknown[] | undefined,
  reports: Reports,
): Map<string, Scope> {
  return new Map(
    (analyzers ?? []).flatMap((analyzer) => {
      const name = textOf(fieldOf(analyzer, 'name'));
      const globs = fieldOf(analyzer, 'lintedGlobs');
      const report = reports.get(name);
      return globs !== undefined && report !== undefined
        ? [[name, { ...scopeOf(globs), report }] as const]
        : [];
    }),
  );
}

function isUnusedDirective(finding: Finding) {
  return UNUSED_DIRECTIVE_RULES.has(finding.rule);
}

function directiveKey(finding: Finding) {
  return JSON.stringify([finding.path, finding.location?.line, finding.location?.column]);
}

function reportersOf(reports: Reports) {
  const reporters = new Map<string, Reporter[]>();
  for (const [name, report] of reports) {
    for (const finding of report.findings.filter(isUnusedDirective)) {
      const key = directiveKey(finding);
      addToGroup(reporters, key, { name, finding });
    }
  }
  return reporters;
}

function owner(reporters: readonly Reporter[]): Reporter {
  return (
    reporters.find(({ name }) => name === PREFERRED_REPORTER) ??
    reporters.reduce((best, reporter) =>
      reporter.name.localeCompare(best.name) < 0 ? reporter : best,
    )
  );
}

function inlineDisabled(report: Report, finding: Finding) {
  return report.findings.some(
    (other) => other.rule === INLINE_DISABLED_RULE && directiveKey(other) === directiveKey(finding),
  );
}

function sharedReporter(reporters: readonly Reporter[]): Reporter | undefined {
  const preferred = owner(reporters);
  const groups = [...Map.groupBy(reporters, ({ name }) => name).values()];
  const ruleSets = groups.map((group) => [
    ...new Set(group.flatMap(({ finding }) => unusedRuleIds(finding.message))),
  ]);
  if (ruleSets.every((rules) => rules.length === 0)) {
    return preferred;
  }
  const shared = ruleSets.reduce((common, rules) => common.filter((rule) => rules.includes(rule)));
  return shared.length === 0
    ? undefined
    : { ...preferred, finding: withUnusedRules(preferred.finding, shared) };
}

function usedByAnotherAnalyzer(
  scopes: ReadonlyMap<string, Scope>,
  finding: Finding,
  reporters: readonly Reporter[],
): boolean {
  const reported = new Set(reporters.map(({ name }) => name));
  return [...scopes].some(
    ([name, scope]) =>
      lintsFile(scope, finding.path) &&
      !inlineDisabled(scope.report, finding) &&
      !reported.has(name),
  );
}

function keptFindings(reports: Reports, scopes: ReadonlyMap<string, Scope>) {
  const kept = new Map<string, Reporter>();
  for (const [key, reporters] of reportersOf(reports)) {
    const selected = sharedReporter(reporters);
    if (selected !== undefined && !usedByAnotherAnalyzer(scopes, selected.finding, reporters)) {
      kept.set(key, selected);
    }
  }
  return kept;
}

function isInlineDisabled(finding: Finding) {
  return finding.rule === INLINE_DISABLED_RULE;
}

function inlineDisabledOwners(reports: Reports, scopes: ReadonlyMap<string, Scope>) {
  const reporters = new Map<string, Reporter[]>();
  for (const [name, report] of reports) {
    for (const finding of scopes.has(name) ? report.findings.filter(isInlineDisabled) : []) {
      const key = directiveKey(finding);
      addToGroup(reporters, key, { name, finding });
    }
  }
  return new Map([...reporters].map(([key, group]) => [key, owner(group).name]));
}

export function withSharedUnusedDirectives<R extends Run>(
  run: R,
  analyzers: readonly unknown[] | undefined,
): R {
  const scopes = lintScopes(analyzers, run.reports);
  if (scopes.size === 0) {
    return run;
  }
  const kept = keptFindings(run.reports, scopes);
  const inlineOwners = inlineDisabledOwners(run.reports, scopes);
  const reports = new Map(
    [...run.reports].map(([name, report]) => [
      name,
      scopes.has(name)
        ? {
            ...report,
            findings: [
              ...report.findings.filter(
                (finding) =>
                  !isUnusedDirective(finding) &&
                  (!isInlineDisabled(finding) || inlineOwners.get(directiveKey(finding)) === name),
              ),
              ...[...kept.values()]
                .filter((reporter) => reporter.name === name)
                .map(({ finding }) => finding),
            ],
          }
        : report,
    ]),
  );
  return { ...run, reports };
}
