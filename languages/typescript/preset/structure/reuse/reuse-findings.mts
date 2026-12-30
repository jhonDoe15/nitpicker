import path from 'node:path';
import { readHeadPolicy, readLayout } from '../../head-policy.mts';
import { resolveModuleSpecifier } from '../../modules/module-resolution.mts';
import { sharedFactFindings } from '../../../../../shared/rules/facts/evaluate.mts';
import { importSourceText, neutralReuseFacts } from './definition-facts.mts';
import {
  baselineFileReader,
  productionFacts,
  productionFunctions,
  svgFiles,
} from './project-files.mts';
import { projectPathOf } from './reuse-paths.mts';
import { memoized } from '../../../../../shared/values/caching/memoized.mts';
import { typescriptFeatureLayout } from '../../coupling/features/feature-layout.mts';
import { iconAssetFindings } from './rules/icon-assets.mts';
import { redefinedLibraryComponentFindings } from './rules/library-components.mts';
import { scriptCheckFindings } from '../../../../../shared/engine-checks/project-checks/script-checks.mts';
import { serverActionFindings } from '../../../../../shared/engine-checks/project-checks/server-actions/server-actions.mts';
import { statedValueFindings } from '../../../../../shared/engine-checks/stated-values/stated-values.mts';
import {
  hasScopePackage,
  readDependencyNames,
  scopePackage,
} from '../../eslint-config/scope-support.mts';
import { exceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import { uniqueFindings } from '../../../../../shared/rules/reuse/reuse-finding.mts';
import type { HeadPolicy } from '../../typed/head-policy-types.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import type {
  ModuleOf,
  ModuleResolution,
  NeutralFacts,
  Resolve,
  ReuseFact,
  ReuseLayout,
} from './typed/reuse-types.mts';

const IGNORED: ModuleResolution = { kind: 'ignored' };

const FACT_RULES = [
  'duplicate-definition',
  'exported-name-collision',
  'sibling-copy-edit',
  'near-duplicate',
  'duplicate-branch',
  'result-slip',
  'parallel-modules',
  'repeated-key-table',
  'foreign-feature-persistence',
];

type RuleContext = {
  readonly analyzerName: string;
  readonly isExcepted: (rule: string, ...candidates: readonly string[]) => boolean;
  readonly resolve: Resolve;
};

function projectTarget(target: ModuleResolution, source: string | undefined): ModuleResolution {
  const located = source === undefined ? undefined : { ...target, path: source };
  if (target.kind === 'file') {
    return located ?? IGNORED;
  }
  if (target.kind !== 'package') {
    return target;
  }
  const { path: _outside, ...unlocated } = target;
  return located ?? unlocated;
}

function projectResolver(projectRoot: string): Resolve {
  const projectPath = memoized(projectPathOf(projectRoot));
  const resolverIn = memoized((from: string) =>
    memoized((specifier: string) => {
      const target = resolveModuleSpecifier(specifier, path.join(projectRoot, from));
      return projectTarget(
        target,
        target.path === undefined ? undefined : projectPath(target.path),
      );
    }),
  );
  return (specifier, from) => resolverIn(from)(specifier);
}

function dependencyReader(projectRoot: string): (packageRoot: string) => ReadonlySet<string> {
  const known = new Map<string, ReadonlySet<string>>();
  return (packageRoot) => {
    const cached = known.get(packageRoot);
    if (cached !== undefined) {
      return cached;
    }
    const names = new Set([
      ...readDependencyNames(path.join(projectRoot, packageRoot)),
      ...readDependencyNames(projectRoot),
    ]);
    known.set(packageRoot, names);
    return names;
  };
}

function reactFindings({
  facts,
  context,
  projectRoot,
  layout,
  react,
}: {
  readonly facts: readonly ReuseFact[];
  readonly context: RuleContext;
  readonly projectRoot: string;
  readonly layout: ReuseLayout;
  readonly react: HeadPolicy['react'];
}): Finding[] {
  const configuredIcon = fieldOf(react, 'iconPackage');
  const iconPackage =
    typeof configuredIcon === 'string' ? configuredIcon : scopePackage(projectRoot, 'icons');
  return [
    ...redefinedLibraryComponentFindings(facts, {
      ...context,
      dependenciesOf: dependencyReader(projectRoot),
    }),
    ...iconAssetFindings(svgFiles(projectRoot, layout), { ...context, iconPackage }),
  ];
}

function isReactInScope(projectRoot: string, enabled: unknown): boolean {
  return enabled === undefined || enabled === null
    ? hasScopePackage(projectRoot, 'react')
    : Boolean(enabled);
}

function reuseFactFindings(
  facts: NeutralFacts,
  {
    analyzerName,
    policy,
    baseline,
    nearDuplicates,
  }: {
    readonly analyzerName: string;
    readonly policy: unknown;
    readonly baseline: unknown;
    readonly nearDuplicates: unknown;
  },
): Finding[] {
  return sharedFactFindings(facts, {
    language: 'typescript',
    analyzerName,
    policy,
    rules: FACT_RULES,
    baseline,
    nearDuplicates,
    withoutEngine: 'notice',
  });
}

function moduleNames(resolve: Resolve): ModuleOf {
  return (specifier, file) => importSourceText(resolve(specifier, file), specifier, file);
}

export function reuseFindings(
  {
    projectRoot,
    analyzerName,
    baselineRoot,
    baselinePaths = new Map<string, string>(),
  }: {
    readonly projectRoot: string;
    readonly analyzerName: string;
    readonly baselineRoot?: string | undefined;
    readonly baselinePaths?: ReadonlyMap<string, string> | undefined;
  },
  environment: NodeJS.ProcessEnv,
): Finding[] {
  const { exceptions, react, rules, layout: configured } = readHeadPolicy(environment);
  const layout = readLayout(environment);
  const resolve = projectResolver(projectRoot);
  const moduleOf = moduleNames(resolve);
  const facts = productionFacts(projectRoot, {
    layout,
    moduleOf,
    environment,
    form: baselineRoot === undefined ? 'compact' : 'whole',
  });
  const { units, nearDuplicates } = productionFunctions(facts, {
    projectRoot,
    moduleOf,
    environment,
  });
  const context = { analyzerName, isExcepted: exceptionMatcher(exceptions), resolve };
  const baseline =
    baselineRoot === undefined
      ? undefined
      : { readFile: baselineFileReader({ projectRoot, baselineRoot, baselinePaths }) };
  const neutral = neutralReuseFacts(facts, units, resolve);
  const featureLayout = typescriptFeatureLayout(configured, layout.sourceRoots);
  const policy = { exceptions, layout: featureLayout };
  const files = facts.map((fact) => fact.path);
  const sources = { projectRoot, files, environment, analyzerName, exceptions, rules };
  return uniqueFindings([
    ...reuseFactFindings(neutral, { analyzerName, policy, baseline, nearDuplicates }),
    ...statedValueFindings(sources),
    ...scriptCheckFindings(sources),
    ...serverActionFindings(sources),
    ...(isReactInScope(projectRoot, react.enabled)
      ? reactFindings({ facts, context, projectRoot, layout, react })
      : []),
  ]);
}
