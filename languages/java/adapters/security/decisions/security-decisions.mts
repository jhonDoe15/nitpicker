import { fieldOf, fieldsOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { javaRelease } from '../../../builds/rulesets/pmd-rulesets.mts';
import { compilerOf } from '../../../builds/typed/lint-plan.mts';
import { keepResults } from '../../jpa/jpa-source-filters.mts';
import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import { sourceTextReader } from '../../reporting/function-locator.mts';
import { sourceView, type SourceView } from '../log-forging/evidence/method-headers.mts';
import { projectEnums } from '../types/project-enums.mts';
import { foldsNoDecision } from './case-folding.mts';
import { fillsFromConfiguration } from './lazy-config.mts';

const PRIVILEGED = new Set([
  'DP_DO_INSIDE_DO_PRIVILEGED',
  'DP_CREATE_CLASSLOADER_INSIDE_DO_PRIVILEGED',
]);
const WITHOUT_SECURITY_MANAGER = 17;

export type DecisionOptions = {
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
  readonly compiler: unknown;
};

type Sources = {
  readonly view: (file: string) => SourceView | undefined;
  readonly isEnum: (name: string) => boolean;
  readonly noSecurityManager: boolean;
};

/** Maven names the javac arguments `compilerArgs`, Gradle names them `args`. */
function withArguments(compiler: unknown): unknown {
  return { args: fieldOf(compiler, 'compilerArgs') ?? [], ...fieldsOf(compiler) };
}

function sourcesOf({ projectRoot, sourceRoots, compiler }: DecisionOptions): Sources {
  const read = sourceTextReader(projectRoot);
  const views = new Map<string, SourceView | undefined>();
  return {
    view: (file) => {
      if (!views.has(file)) {
        const source = read(file);
        views.set(file, source === undefined ? undefined : sourceView(source));
      }
      return views.get(file);
    },
    isEnum: projectEnums(projectRoot, sourceRoots),
    noSecurityManager:
      compiler !== undefined &&
      javaRelease(compilerOf(withArguments(compiler))) >= WITHOUT_SECURITY_MANAGER,
  };
}

function placeOf(result: SarifResult) {
  const location = result.locations?.[0]?.physicalLocation;
  return { file: location?.artifactLocation?.uri, region: location?.region };
}

function keptAt(result: SarifResult, rule: string, sources: Sources): boolean {
  const { file, region } = placeOf(result);
  const view = file?.endsWith('.java') === true ? sources.view(file) : undefined;
  if (file === undefined || view === undefined || typeof region !== 'object' || region === null) {
    return true;
  }
  const line = numberOr(Reflect.get(region, 'startLine'), 0);
  return rule === 'IMPROPER_UNICODE'
    ? !foldsNoDecision({ view, isEnum: sources.isEnum }, file, line)
    : !fillsFromConfiguration(view, line, sources.isEnum);
}

function kept(result: SarifResult, sources: Sources): boolean {
  const rule = textOf(result.ruleId);
  if (PRIVILEGED.has(rule)) {
    return !sources.noSecurityManager;
  }
  if (rule !== 'IMPROPER_UNICODE' && rule !== 'LI_LAZY_INIT_STATIC') {
    return true;
  }
  return keptAt(result, rule, sources);
}

/**
 * The SpotBugs report without the rows nothing can act on: case folding that decides nothing, a lazy immutable
 * value read from configuration, and the security manager advice on a target that has none.
 */
export function withoutIdleSecurity(log: SarifLog, options: DecisionOptions): SarifLog {
  const sources = sourcesOf(options);
  return keepResults(log, (result) => kept(result, sources));
}
