import { pathToFileURL } from 'node:url';
import path from 'node:path';
import {
  type StaticCheckOptions,
  parseArguments,
  requiredString,
  normalizedRelativePath,
} from './static-checks/arguments.mts';
import type { Finding } from './static-checks/shared.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import {
  type CruiseReport,
  type CruiseSummary,
  type CruiseViolation,
  loadDependencyGraph,
  sharedReachPath,
} from './typed/checks/static-checks.mts';
import { readLayout } from '../preset/head-policy.mts';
import { existingRoots } from '../preset/layout.mts';
import type { AdapterOutput } from './typed/output/adapter-output.mts';
import { applyAreaExceptions } from './exceptions/area-exceptions.mts';
import { withTypeScriptHint } from './hints/tool-failure-hint.mts';
import { REACH_THROUGH_SHARED_RULE } from '../preset/architecture/strict-boundary-rules.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';
import { compactJsonLines, writePieces } from '../../../shared/values/json/pieces/json-pieces.mts';
import { DRIVE_ROOT } from '../../../shared/patterns/file-patterns.mts';

type ViolationText = {
  readonly violation: CruiseViolation;
  readonly rule: string;
  readonly from: string;
  readonly to: string;
  readonly cycle: readonly string[] | undefined;
};

const invokedPath = process.argv[1];

export async function hostedRun(
  args: readonly string[],
  output: AdapterOutput,
  environment: Environment,
): Promise<number> {
  try {
    const options = parseArguments(args, environment);
    const findings = await runStaticCheck(options, environment);
    writePieces(compactJsonLines({ findings }), (text) => output.stdout.write(text));
    output.stdout.write('\n');
    return 0;
  } catch (failure) {
    const error = withTypeScriptHint(failure);
    output.stderr.write(
      `Static quality adapter failed: ${withInternalFrames(error.message, failure)}\n`,
    );
    return 2;
  }
}

if (
  invokedPath !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(invokedPath)).href
) {
  const exitCode = await hostedRun(process.argv.slice(2), process, process.env);
  if (exitCode !== 0) {
    process.exitCode = exitCode;
  }
}

export async function runStaticCheck(
  options: StaticCheckOptions,
  environment: Environment,
): Promise<Finding[]> {
  switch (options.kind) {
    case 'prettier': {
      const { runPrettier } = await import('./static-checks/prettier.mts');
      return runPrettier(options);
    }
    case 'typecheck': {
      const { runTypecheck } = await import('./static-checks/typescript.mts');
      return runTypecheck({ ...options, environment });
    }
    case 'architecture':
      return runArchitecture(options);
    default:
      throw new Error(`Unsupported static check: ${options.kind}`);
  }
}

async function runArchitecture(options: StaticCheckOptions): Promise<Finding[]> {
  if (options.patterns.length === 0) {
    throw new Error('Architecture requires at least one --pattern');
  }
  const layout = readLayout();
  if (layout.projectCodeFiles(options.projectRoot).length === 0) {
    return [];
  }
  const patterns = existingRoots(options.projectRoot, options.patterns);
  if (patterns.length === 0) {
    return [];
  }
  const report = await loadDependencyGraph({
    projectRoot: options.projectRoot,
    policyRoot: options.policyRoot,
    liveProjectRoot: options.liveProjectRoot,
    patterns,
    exclude: options.exclude,
    includeOnly: options.includeOnly,
    configRelativePath: options.configRelativePath,
    reportsConfigErrors: true,
  });
  return applyAreaExceptions(normalizeArchitectureViolations(report, options.analyzerName));
}

function ownedBySnapshot(violation: CruiseViolation): boolean {
  if (typeof violation.from !== 'string' || isInSnapshot(displayedPath(violation.from))) {
    return true;
  }
  return (
    violation.type === 'cycle' && (canonicalCycle(violation.cycle)?.some(isInSnapshot) ?? false)
  );
}

function reportedViolations(violations: readonly unknown[], modules: unknown): CruiseViolation[] {
  const moduleList: unknown[] = Array.isArray(modules) ? modules : [];
  return violations
    .map(violationOf)
    .filter(ownedBySnapshot)
    .flatMap((violation): CruiseViolation[] => {
      if (nameOf(violation.rule) !== REACH_THROUGH_SHARED_RULE) {
        return [violation];
      }
      const via = sharedReachPath(violation, moduleList);
      return via === undefined ? [] : [{ ...violation, via: via.map((name) => ({ name })) }];
    });
}

export function normalizeArchitectureViolations(
  report: CruiseReport | undefined,
  analyzerName: string,
): Finding[] {
  const violations = report?.summary?.violations;
  if (!Array.isArray(violations)) {
    throw new TypeError('dependency-cruiser report is missing summary.violations');
  }
  const occurrences = new Map<string, number>();
  const comments = ruleComments(report?.summary);
  return reportedViolations(violations, report?.modules).map((violation, index) => {
    const context = `dependency-cruiser violation ${String(index)}`;
    const rule = requiredString(nameOf(violation.rule), `${context}.rule.name`);
    const severity = requiredString(severityOf(violation.rule), `${context}.rule.severity`);
    const fromText = requiredString(violation.from, `${context}.from`);
    const cycle = violation.type === 'cycle' ? canonicalCycle(violation.cycle) : undefined;
    const from =
      cycle === undefined ? normalizedRelativePath(fromText, context) : displayedPath(fromText);
    const to = displayedPath(requiredString(violation.to, `${context}.to`));
    const semanticIdentity = cycle === undefined ? `target:${to}` : `cycle:${cycle.join('>')}`;
    const first = cycle?.[0];
    const canonicalPath = first !== undefined && isInSnapshot(first) ? first : from;
    const occurrenceKey = JSON.stringify([rule, canonicalPath, semanticIdentity]);
    const occurrence = (occurrences.get(occurrenceKey) ?? 0) + 1;
    occurrences.set(occurrenceKey, occurrence);
    return {
      tool: analyzerName,
      rule,
      path: canonicalPath,
      identity: `${semanticIdentity}|occurrence:${String(occurrence)}`,
      message: withComment(violationText({ violation, rule, from, to, cycle }), comments.get(rule)),
      classification: severity === 'error' ? 'enforceable' : 'descriptive',
    };
  });
}

function violationText({ violation, rule, from, to, cycle }: ViolationText): string {
  if (cycle !== undefined) {
    return `Dependency cycle: ${cycle.join(' -> ')} -> ${cycle[0] ?? ''}`;
  }
  return violation.type === 'module' && from === to
    ? `${from} breaks the ${rule} rule`
    : `${from} must not depend on ${to}${viaText(violation.via)}`;
}

function displayedPath(value: string): string {
  return path.posix.normalize(value.replaceAll('\\', '/')).replace(/^\.\//, '');
}

function isInSnapshot(value: string): boolean {
  return !(value.startsWith('../') || path.posix.isAbsolute(value) || DRIVE_ROOT.test(value));
}

function canonicalCycle(value: unknown): string[] | undefined {
  if (!Array.isArray(value) || value.length === 0) {
    return undefined;
  }
  const items: unknown[] = value;
  const names = items.map(nameOf);
  if (!names.every((name): name is string => typeof name === 'string' && name.length > 0)) {
    return undefined;
  }
  const paths = names.map(displayedPath);
  const rotations = paths.map((_, index) => [...paths.slice(index), ...paths.slice(0, index)]);
  const inSnapshot = rotations.filter(([first]) => first !== undefined && isInSnapshot(first));
  return (inSnapshot.length > 0 ? inSnapshot : rotations).reduce((first, next) =>
    next.join('\0').localeCompare(first.join('\0')) < 0 ? next : first,
  );
}

function ruleComments(summary: CruiseSummary | undefined): Map<string, string> {
  const rules: unknown[] = [
    ...(summary?.ruleSetUsed?.forbidden ?? []),
    ...(summary?.ruleSetUsed?.required ?? []),
  ];
  return new Map(
    rules.flatMap((rule): [string, string][] => {
      const name = nameOf(rule);
      const comment = commentOf(rule);
      return typeof name === 'string' && typeof comment === 'string' ? [[name, comment]] : [];
    }),
  );
}

function violationOf(value: unknown): CruiseViolation {
  return typeof value === 'object' && value !== null ? value : {};
}

function severityOf(rule: unknown): unknown {
  return typeof rule === 'object' && rule !== null && 'severity' in rule
    ? rule.severity
    : undefined;
}

function commentOf(rule: unknown): unknown {
  return typeof rule === 'object' && rule !== null && 'comment' in rule ? rule.comment : undefined;
}

function nameOf(item: unknown): unknown {
  return typeof item === 'object' && item !== null && 'name' in item ? item.name : undefined;
}

function withComment(message: string, comment: string | undefined): string {
  return comment === undefined ? message : `${message}. ${comment}`;
}

function viaText(via: unknown): string {
  if (!Array.isArray(via) || via.length < 2) {
    return '';
  }
  const items: unknown[] = via;
  const steps = items.slice(0, -1).map((step) => {
    const name = nameOf(step);
    return typeof name === 'string' ? displayedPath(name) : '?';
  });
  return ` through ${steps.join(' -> ')}`;
}
