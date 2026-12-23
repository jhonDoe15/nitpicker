import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { createIdentityCounter } from '../../../../shared/ingest/report-records.mts';
import { exceptionHint as hintFor } from '../../../../shared/rules/exceptions.mts';
import { isIntegrationTest } from '../test-times/integration-tests.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import {
  isLayerPackage,
  type LayerPackage,
  layerPackageMessage,
  layerPackages,
} from './layer-packages.mts';
import { CONTRACT_RULE, contractEntry, keepsContract, simpleName } from './contract-types.mts';
import type {
  ArchEntry,
  ArchKeptOptions,
  ArchFinding,
  ArchOptions,
  ArchTarget,
  ArchViolation,
} from './spring-arch-types.mts';
import { SPRING_ARCH_MESSAGES } from './spring-arch-messages.mts';

const exceptionHint: (rule: string, path: string) => string = hintFor;
const newCounter: () => (identity: string) => string = createIdentityCounter;

export const SPRING_ARCH_REPORT = 'spring-arch.json';
const TOOL = 'archunit';
const SPRING_RULE_PREFIX = 'spring-';

export const SPRING_ARCH_RULES = Object.keys(SPRING_ARCH_MESSAGES);

const PLACEMENT = 'spring-test-placement';
const DEMO_SKIPPED = new Set(['spring-layout', PLACEMENT]);
const REQUEST_STATE = 'spring-request-state';
const TYPED_FIELD = 'spring-typed-request-field';
const UNMAPPED = 'spring-unmapped-exception';
const TOO_WIDE = 'spring-test-context-too-wide';
const VERBATIM_DETAILS = new Set([REQUEST_STATE, TYPED_FIELD, UNMAPPED, TOO_WIDE]);
const BOUNDARY = 'spring-feature-boundary';
const DEPENDENCY_RULES = new Set([
  'spring-controller-repository',
  'spring-controller-controller',
  'spring-repository-service',
  'spring-service-web',
]);

function packageOf(name: string): string {
  return name.includes('.') ? name.slice(0, name.lastIndexOf('.')) : '';
}

function shortDetail(rule: string, detail: string): string {
  return VERBATIM_DETAILS.has(rule) ? detail : detail.split(':').map(simpleName).join(':');
}

function identityDetail(rule: string, short: string): string {
  if (rule === UNMAPPED) {
    return short.split(':').slice(0, 2).join(':');
  }
  return VERBATIM_DETAILS.has(rule) ? (short.split(':')[0] ?? '') : short;
}

function targetOf(detail: string, root: string): ArchTarget {
  const packageName = packageOf(detail);
  const [segment = ''] = packageName.slice(root.length + 1).split('.');
  return { packageName, rootPackage: `${root}.${segment}` };
}

function layerPackageEntry({ first, classes }: LayerPackage, root: string): ArchEntry {
  const layer = first.detail;
  const single = describeEntry(first, root);
  return {
    key: layer,
    symbol: single.symbol,
    message: classes.length === 1 ? single.message : layerPackageMessage(layer, classes, root),
  };
}

function describeEntry({ rule, className, detail }: ArchViolation, root: string): ArchEntry {
  if (rule === CONTRACT_RULE) {
    return contractEntry(className, detail);
  }
  const describe = SPRING_ARCH_MESSAGES[rule];
  if (describe === undefined) {
    throw new Error(`Unknown Spring architecture rule ${rule} in ${SPRING_ARCH_REPORT}`);
  }
  const simple = simpleName(className);
  const short = shortDetail(rule, detail);
  const key = identityDetail(rule, short);
  return {
    key: key === '' ? simple : `${simple}|${key}`,
    symbol: simple,
    message: describe({
      simple,
      detail: short,
      root,
      target: root === '' ? { packageName: '', rootPackage: '' } : targetOf(detail, root),
    }),
  };
}

function isUnitSource(file: string): boolean {
  const sourceSet = /(?:^|[/\\])src[/\\]([^/\\]+)[/\\](?:java|kotlin|groovy)[/\\]/u.exec(file)?.[1];
  return sourceSet === undefined || sourceSet === 'test' || sourceSet === 'main';
}

function keepsPlacement({ rule, className }: ArchViolation, filePath: string): boolean {
  return !(
    rule === PLACEMENT && isIntegrationTest({ className, unitSource: isUnitSource(filePath) })
  );
}

function keepsBoundary(violation: ArchViolation, options: ArchKeptOptions): boolean {
  return !(
    violation.rule === BOUNDARY &&
    (options.shown.has(dependencyKey(violation)) || options.isGeneratedTarget?.(violation.detail))
  );
}

function keepsRule(violation: ArchViolation, filePath: string, options: ArchKeptOptions): boolean {
  const { rule } = violation;
  return (
    (options.spring !== false || !rule.startsWith(SPRING_RULE_PREFIX)) &&
    !(options.demoModule && DEMO_SKIPPED.has(rule)) &&
    keepsPlacement(violation, filePath) &&
    keepsBoundary(violation, options)
  );
}

function isKept(
  violation: ArchViolation,
  filePath: string | undefined,
  options: ArchKeptOptions,
): boolean {
  if (filePath === undefined) {
    return false;
  }
  if (violation.rule === CONTRACT_RULE) {
    return keepsContract(violation.detail, filePath, options.isFeatureFace ?? (() => false));
  }
  return keepsRule(violation, filePath, options);
}

function violationPath(
  resolvePath: ArchOptions['resolvePath'],
  { className, fileName }: ArchViolation,
): string | undefined {
  return resolvePath(className, fileName === '' ? undefined : fileName);
}

function dependencyKey({ className, detail }: ArchViolation): string {
  return `${className}|${detail}`;
}

function shownDependencies(
  violations: readonly ArchViolation[],
  resolvePath: ArchOptions['resolvePath'],
  isExcepted: (rule: string, file: string | undefined) => boolean,
): Set<string> {
  return new Set(
    violations
      .filter(
        (violation) =>
          DEPENDENCY_RULES.has(violation.rule) &&
          !isExcepted(`${TOOL}/${violation.rule}`, violationPath(resolvePath, violation)),
      )
      .map(dependencyKey),
  );
}

function violationOf(value: unknown): ArchViolation {
  return {
    rule: textOf(fieldOf(value, 'rule')),
    className: textOf(fieldOf(value, 'className')),
    detail: textOf(fieldOf(value, 'detail')),
    fileName: textOf(fieldOf(value, 'fileName')),
  };
}

export function readSpringArchFindings(reportRoot: string, options: ArchOptions): ArchFinding[] {
  const { resolvePath, isExcepted = () => false } = options;
  const file = path.join(reportRoot, SPRING_ARCH_REPORT);
  if (!existsSync(file)) {
    throw new Error(`The Spring architecture report ${SPRING_ARCH_REPORT} is missing`);
  }
  const report: unknown = JSON.parse(readFileSync(file, 'utf8'));
  const rootValue = fieldOf(report, 'root');
  const root = typeof rootValue === 'string' ? rootValue : '';
  const violations = listOf(fieldOf(report, 'violations')).map(violationOf);
  const shown = shownDependencies(violations, resolvePath, isExcepted);
  const layers = layerPackages(violations, (violation) => {
    const kept = violationPath(resolvePath, violation);
    return kept === undefined ||
      !isKept(violation, kept, { ...options, shown }) ||
      isExcepted(`${TOOL}/${violation.rule}`, kept)
      ? undefined
      : kept;
  });
  const counters = new Map<string | undefined, (identity: string) => string>();
  return violations.flatMap((violation) => {
    const { rule } = violation;
    const filePath = violationPath(resolvePath, violation);
    if (filePath === undefined || !isKept(violation, filePath, { ...options, shown })) {
      return [];
    }
    const layer = isLayerPackage(violation) ? layers.get(violation.detail) : undefined;
    if (layer !== undefined && layer.first !== violation) {
      return [];
    }
    const entry =
      layer === undefined ? describeEntry(violation, root) : layerPackageEntry(layer, root);
    const unique = counters.get(filePath) ?? newCounter();
    counters.set(filePath, unique);
    return [
      {
        tool: TOOL,
        rule,
        path: filePath,
        identity: unique(`${rule}:${entry.key}`).slice(rule.length + 1),
        message: `${entry.message} ${exceptionHint(`${TOOL}/${rule}`, filePath)}`,
        allowedForm: entry.message,
        classification: 'enforceable',
        symbol: entry.symbol,
      },
    ];
  });
}
