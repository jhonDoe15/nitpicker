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
  ArchMessage,
  ArchFinding,
  ArchOptions,
  ArchTarget,
  ArchViolation,
} from './spring-arch-types.mts';

const exceptionHint: (rule: string, path: string) => string = hintFor;
const newCounter: () => (identity: string) => string = createIdentityCounter;

export const SPRING_ARCH_REPORT = 'spring-arch.json';
const TOOL = 'archunit';
const ANY_SETTER = 'any-setter';
const SPRING_RULE_PREFIX = 'spring-';

export const SPRING_ARCH_MESSAGES: Readonly<Record<string, ArchMessage | undefined>> = {
  'spring-layout': ({ simple, detail, root }) =>
    detail === ''
      ? `Put ${simple} in a feature package ${root}.<feature>: the root package ${root} holds only the application, @Configuration and @ConfigurationProperties classes.`
      : `Put ${simple} in the feature package it belongs to, ${root}.<feature>, which holds that feature's controller, service and repository together (pure utilities go to ${root}.shared); "${detail}" is a layer package.`,
  'spring-feature-boundary': ({ simple, detail, target, root }) =>
    `Have ${simple} use only the classes directly in ${target.rootPackage}, or move what both need to ${root}.shared: ${detail} is internal to that feature (${target.packageName}).`,
  'spring-shared-pure': ({ simple, detail, target, root }) =>
    detail === ''
      ? `Move ${simple} into the feature that owns it: ${root}.shared holds only pure utilities, not Spring beans or entities.`
      : `Move ${simple} into the package that uses it, or drop its use of ${detail}: ${root}.shared holds pure utilities and depends on no feature package such as ${target.rootPackage}.`,
  'spring-controller-repository': ({ simple, detail }) =>
    `Have ${simple} call a service that uses ${detail}: controllers call services only, not repositories or data access.`,
  'spring-controller-entity': ({ simple, detail }) => {
    const [method = '', entity = ''] = detail.split(':');
    return `Take and return a record (DTO) in ${simple}.${method} and map it in the service: the entity ${entity} stays out of controller signatures.`;
  },
  'spring-service-web': ({ simple, detail }) =>
    `Keep ${simple} free of web types: take and return plain values, throw a domain exception for errors, and map them to and from ${detail} in the controller or a @ControllerAdvice.`,
  'spring-controller-controller': ({ simple, detail }) =>
    `Move what ${simple} needs from ${detail} into a service both controllers call: a controller handles its own requests and does not hold another controller.`,
  'spring-repository-service': ({ simple, detail }) =>
    `Have the service call ${simple} and pass it what it needs from ${detail}: a repository only reads and writes data and depends on no service.`,
  'spring-scope-capture': ({ simple, detail }) => {
    const parts = detail.split(':');
    const [scope = '', bean = ''] = parts.slice(parts.length - 2);
    const method = parts.length > 2 ? (parts[0] ?? '') : '';
    const consumer = method === '' ? simple : `the bean ${simple}.${method}`;
    return `Inject ObjectProvider<${bean}> into ${consumer} and call getObject() per use, or give ${bean} a scoped proxy (proxyMode = ScopedProxyMode.TARGET_CLASS): a singleton gets one ${bean} when it is created, which fails outside a ${scope} and otherwise keeps the first ${scope}'s bean.`;
  },
  'ddd-aggregate-reference': ({ simple, detail }) =>
    `Refer to ${detail} by its identifier or an Association<${detail}, ID> in ${simple}: ${detail} is the root of another aggregate, and holding it lets one aggregate change another outside its consistency boundary.`,
  'ddd-foreign-entity': ({ simple, detail }) => {
    const [aggregate = '', entity = ''] = detail.split(':');
    return `Refer to ${aggregate} by its identifier in ${simple} instead of holding ${entity}: ${entity} belongs to the aggregate ${aggregate}, and an entity belongs to exactly one aggregate.`;
  },
  'ddd-value-object-reference': ({ simple, detail }) =>
    `Hold the identifier of ${detail} in ${simple}, not the object: a value object is compared by its values, and ${detail} is an entity with an identity and lifecycle of its own.`,
  'spring-request-state': ({ simple, detail }) => {
    const [field = '', op = '', label = ''] = detail.split(':');
    const shared = field.includes('.');
    const where = shared ? `the static field ${field}` : `${simple}.${field}`;
    const owner = shared
      ? 'a static field is shared by every request'
      : `${simple} is a singleton that every request shares`;
    return `Pass the request data from ${label} on through parameters and return values instead of ${storing(op, where)}: ${owner}, so request data kept there leaks between users and races between threads. Per-request data belongs in a @RequestScope bean, and a cache needs a size and an expiry (Spring Cache, Caffeine).`;
  },
  'spring-typed-request-field': ({ detail }) => {
    const [member = '', kind = '', handler = ''] = detail.split(':');
    return kind === ANY_SETTER
      ? `Declare the properties ${handler} accepts as typed fields instead of collecting unknown keys with @JsonAnySetter on ${member}: it takes any key and value a client sends, unvalidated.`
      : `Type ${member} with a record or an enum and validate it: ${handler} binds it from the request, and an Object, JsonNode or Map<String, Object> field, or a collection of those, skips validation and lets a client send any shape. A Map with typed values, such as Map<String, String>, is fine.`;
  },
  'spring-unmapped-exception': ({ simple, detail }) => {
    const [method = '', error = '', path = ''] = detail.split(':');
    const through = path === '' ? '' : ` (through ${path.split(',').join(', ')})`;
    return `Map ${error} to a status: ${simple}.${method} can throw it${through}, and no @ExceptionHandler, @ResponseStatus or ResponseStatusException maps it, so the client gets a 500. Add an @ExceptionHandler for it (or a base class) in a @RestControllerAdvice, or annotate it with @ResponseStatus. An exception fits a class that only signals a server fault.`;
  },
  'spring-test-placement': ({ simple }) =>
    `Run ${simple} as an integration test. Move it to an integration test source set or rename it ${simple.replace(/Tests?$/u, '')}IT for Maven Failsafe. Both options preserve package-private access. A package named integration, it or e2e also counts.`,
  'spring-no-dirties-context': ({ simple }) =>
    `Reset state in ${simple} itself, or test the class without a Spring context: @DirtiesContext rebuilds the context and slows the suite.`,
};

export const SPRING_ARCH_RULES = Object.keys(SPRING_ARCH_MESSAGES);

const PLACEMENT = 'spring-test-placement';
const DEMO_SKIPPED = new Set(['spring-layout', PLACEMENT]);
const REQUEST_STATE = 'spring-request-state';
const TYPED_FIELD = 'spring-typed-request-field';
const UNMAPPED = 'spring-unmapped-exception';
const VERBATIM_DETAILS = new Set([REQUEST_STATE, TYPED_FIELD, UNMAPPED]);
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

function storing(op: string, where: string): string {
  if (op === '=') {
    return `assigning it to ${where}`;
  }
  return op === '[]'
    ? `writing it into an element of ${where}`
    : `passing it to ${where} with ${op}()`;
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

function keepsPlacement(violation: ArchViolation, filePath: string): boolean {
  const { rule, className } = violation;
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
