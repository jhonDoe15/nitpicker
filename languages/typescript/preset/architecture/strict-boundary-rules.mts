import { rootPattern } from '../layout/source-root/root-paths.mts';
import { layoutFeatures, layoutFeaturesFor, testFilePaths } from './strict-layout.mts';
import { isTypeOnlyDependency } from '../dependency-graph/cruise.mts';
import { canonicalRule as untypedCanonicalRule } from '../../../../shared/exceptions/rule-names.mts';
import { globToRegExpSource as untypedGlobToRegExpSource } from '../../../../shared/paths/glob.mts';
import { perLayout, readHeadPolicy } from '../head-policy.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  idAndRandomLibraries,
  loggers,
  networkAndDatabaseClients,
  pureNodeModulePattern,
  reachableIoPatterns,
  resolvedPackagePattern,
} from './domain-packages.mts';
import type {
  BoundaryException,
  BoundaryRule,
  ReachModule,
  ReachViolation,
} from './typed/rule-types.mts';

const canonicalRule: (rule: string) => string = untypedCanonicalRule;
const globToRegExpSource: (glob: string) => string = untypedGlobToRegExpSource;
type RuleLayout = { readonly sourceRoots: readonly string[]; readonly javascript: boolean };

type LayoutRules = { readonly domain: { readonly path: string }; readonly rules: BoundaryRule[] };

export function publicIndexFor({ javascript }: { readonly javascript: boolean }): string {
  return javascript
    ? 'public index.js or index.mjs (src/main/features/<name>/index.js)'
    : 'public index.ts (src/main/features/<name>/index.ts)';
}

const codeFile = '\\.[cm]?[jt]sx?$';

const EXCEPTION_ROUTE =
  ' An exception fits only when it is deliberate; its paths are the importing files.';

export const STRICT_BOUNDARY_RULE_NAMES: readonly string[] = [
  'feature-internals-only-through-index',
  'features-do-not-import-other-feature-internals',
  'shared-does-not-import-features',
  'features-do-not-import-composition-root',
  'domain-does-not-import-adapters',
  'domain-does-not-import-node-io',
  'domain-does-not-import-network-or-database-clients',
  'domain-does-not-import-the-logger',
  'domain-does-not-import-module-state',
  'domain-does-not-import-id-libraries',
  'domain-does-not-reach-io-through-shared',
];

const ERROR_SEVERITY = 'error';

type Domain = LayoutRules['domain'];

type FeatureParts = {
  readonly layout: RuleLayout;
  readonly features: ReturnType<typeof layoutFeaturesFor>;
};

function featureRules({ layout, features }: FeatureParts): BoundaryRule[] {
  const sourceRoot = rootPattern(layout.sourceRoots);
  const publicIndex = publicIndexFor(layout);
  const { featureRoot, shared, compositionRoot } = features;
  return [
    {
      name: 'feature-internals-only-through-index',
      severity: ERROR_SEVERITY,
      comment: `Import a feature only through its ${publicIndex}, not its internal files.`,
      from: { path: `(?:^|/)${sourceRoot}`, pathNot: `${featureRoot}/` },
      to: { path: `${featureRoot}/[^/]+/(?!index${codeFile})` },
    },
    {
      name: 'features-do-not-import-other-feature-internals',
      severity: ERROR_SEVERITY,
      comment: `Import another feature only through its ${publicIndex}, not its internal files.`,
      from: { path: `${featureRoot}/([^/]+)/` },
      to: {
        path: `${featureRoot}/[^/]+/(?!index${codeFile})`,
        pathNot: `${featureRoot}/$1/`,
      },
    },
    {
      name: 'shared-does-not-import-features',
      severity: ERROR_SEVERITY,
      comment:
        'Shared code does not import features. Move the dependency into the feature, or pass it in as a parameter from the composition root.',
      from: { path: shared },
      to: { path: featureRoot },
    },
    {
      name: 'features-do-not-import-composition-root',
      severity: ERROR_SEVERITY,
      comment:
        'Features do not import the composition root. Accept the dependency as a parameter; only the composition root wires features together.',
      from: { path: featureRoot },
      to: { path: compositionRoot },
    },
  ];
}

function domainImportRules(domain: Domain, feature: string): BoundaryRule[] {
  return [
    {
      name: 'domain-does-not-import-adapters',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ stays pure and may not import adapters/. Define the dependency as a type in domain/ and let adapters/ implement it.',
      from: domain,
      to: { path: `${feature}/adapters/` },
    },
    {
      name: 'domain-does-not-import-node-io',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ may import only pure Node modules (path, url, util, assert, buffer, events, string_decoder, punycode, querystring, and their subpaths such as path/posix). Do the I/O in adapters/ and pass the result in as a parameter.',
      from: domain,
      to: {
        dependencyTypes: ['core'],
        pathNot: pureNodeModulePattern,
      },
    },
    {
      name: 'domain-does-not-import-network-or-database-clients',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ may not import network or database clients. Call the client from adapters/ and pass the data into domain/ as a parameter.',
      from: domain,
      to: { path: resolvedPackagePattern(networkAndDatabaseClients) },
    },
  ];
}

function domainReachRules(domain: Domain): BoundaryRule[] {
  return [
    {
      name: 'domain-does-not-import-the-logger',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ may not import the logger. Return a result describing what happened and let adapters/ log it.',
      from: domain,
      to: {
        path: [
          resolvedPackagePattern(loggers),
          `(?:^|/)(?:logger|logging|log)(?:/index)?${codeFile}`,
          '(?:^|/)(?:logger|logging)/',
        ],
      },
    },
    {
      name: 'domain-does-not-import-module-state',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ may not import module state (state/, *-state, *-store files). Receive the state as a parameter and return the new value.',
      from: domain,
      to: {
        path: [`(?:^|/)state/`, `(?:^|/)[^/]*[.-](?:state|store)${codeFile}`],
      },
    },
    {
      name: 'domain-does-not-import-id-libraries',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ may not import ID or random-data libraries (uuid, nanoid, cuid, ulid, faker). Take the ID as a parameter from adapters/.',
      from: domain,
      to: { path: resolvedPackagePattern(idAndRandomLibraries) },
    },
    {
      name: 'domain-does-not-reach-io-through-shared',
      severity: ERROR_SEVERITY,
      comment:
        'domain/ reaches Node I/O or a client through a shared/ module it imports. Move that dependency out of the shared module, or do the work in adapters/ and pass the result into domain/ as a parameter.',
      from: domain,
      to: { path: reachableIoPatterns, reachable: true },
    },
  ];
}

function layoutRulesFor(layout: RuleLayout): LayoutRules {
  const features = layoutFeaturesFor(layout.sourceRoots);
  const domain = { path: `${features.feature}/domain/` };
  const rules = [
    ...featureRules({ layout, features }),
    ...domainImportRules(domain, features.feature),
    ...domainReachRules(domain),
  ];
  return { domain, rules };
}

const layoutRules: () => LayoutRules = perLayout(layoutRulesFor);

function withTestFilesExcluded(rule: BoundaryRule, domain: LayoutRules['domain']): BoundaryRule {
  return rule.from === domain ? { ...rule, from: { ...domain, pathNot: testFilePaths() } } : rule;
}

function withExceptionRoute(rule: BoundaryRule): BoundaryRule {
  return rule.name.startsWith('domain-')
    ? { ...rule, comment: `${rule.comment}${EXCEPTION_ROUTE}` }
    : rule;
}

function withExceptions(
  rule: BoundaryRule,
  exceptions: readonly BoundaryException[],
): BoundaryRule {
  const lifted = exceptions
    .filter((exception) => canonicalRule(exception.rule) === rule.name)
    .flatMap(({ paths }) => paths.map(globToRegExpSource));
  if (lifted.length === 0) {
    return rule;
  }
  const existing = [rule.from.pathNot ?? []].flat();
  return { ...rule, from: { ...rule.from, pathNot: [...existing, ...lifted] } };
}

function boundaryExceptions(exceptions: readonly unknown[]): BoundaryException[] {
  return exceptions.map((exception) => ({
    rule: textOf(fieldOf(exception, 'rule')),
    paths: textsOf(fieldOf(exception, 'paths')),
  }));
}

export function strictBoundaryRulesFor(exceptions: readonly BoundaryException[]): BoundaryRule[] {
  const { domain, rules } = layoutRules();
  return rules
    .map((rule) => withTestFilesExcluded(rule, domain))
    .map(withExceptionRoute)
    .map((rule) => withExceptions(rule, exceptions));
}

export function strictBoundaryRules(): BoundaryRule[] {
  return strictBoundaryRulesFor(boundaryExceptions(readHeadPolicy().exceptions));
}

export const REACH_THROUGH_SHARED_RULE = 'domain-does-not-reach-io-through-shared';

const featureOrCompositionRoot: () => RegExp = perLayout(() => {
  const { featureRoot, compositionRoot } = layoutFeatures();
  return new RegExp(`${featureRoot}/|${compositionRoot}`);
});

function runtimeTargets(modules: ReadonlyMap<string, ReachModule>, source: string): string[] {
  return (modules.get(source)?.dependencies ?? [])
    .filter((dependency) => !isTypeOnlyDependency(dependency))
    .map(({ resolved }) => resolved);
}

export function sharedReachPath(
  violation: ReachViolation,
  moduleList: readonly ReachModule[],
): string[] | undefined {
  const modules = new Map(moduleList.map((module) => [module.source, module]));
  const firstSteps = runtimeTargets(modules, violation.from).filter(
    (step) => step !== violation.to && !featureOrCompositionRoot().test(step),
  );
  const seen = new Set([violation.from, ...firstSteps]);
  const pending = firstSteps.map((step) => [step]);
  for (const candidate of pending) {
    const last = candidate.at(-1);
    if (last === violation.to) {
      return candidate;
    }
    const next = [...new Set(runtimeTargets(modules, String(last)))].filter(
      (step) => !seen.has(step),
    );
    for (const step of next) {
      seen.add(step);
      pending.push([...candidate, step]);
    }
  }
  return undefined;
}
