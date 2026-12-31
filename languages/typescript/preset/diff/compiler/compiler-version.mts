import { compilerOf, tsrsBuild } from '../../../adapters/typed-engine/compiler-binary.mts';
import { typedLinterKey } from '../../../adapters/oxlint/programs/typed-linter/typed-linter-choice.mts';
import { CUSTOM_RULES_ANALYZER } from '../../../../../shared/custom-rules/settings.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { withOtherCompilerSizes } from '../memory-scales.mts';
import type { AnalyzerBody } from '../typed/analyzer-types.mts';
import { withoutTypecheckCarrier } from './typecheck-carrier.mts';

const COMPILER_FREE_ANALYZERS = new Set([
  'coverage',
  'mutation',
  'test-console',
  'test-runtime',
  'crap',
  'prettier-format',
  'duplicates',
  'dead-code',
]);

const LINT_ANALYZERS = 'eslint-';

function readsCompiler(analyzer: AnalyzerBody): boolean {
  return (
    (analyzer.policyFromPackage === true || analyzer.name === CUSTOM_RULES_ANALYZER) &&
    !COMPILER_FREE_ANALYZERS.has(analyzer.name)
  );
}

function withBuild<Analyzer extends AnalyzerBody>(analyzer: Analyzer, build: string): Analyzer {
  const resolveVersion = analyzer.resolveVersion;
  return resolveVersion === undefined
    ? analyzer
    : {
        ...analyzer,
        resolveVersion: (projectRoot: string) => `${String(resolveVersion(projectRoot))};${build}`,
      };
}

function withLinterBuild<Analyzer extends AnalyzerBody>(
  analyzers: readonly Analyzer[],
  headPolicy: unknown,
  environment: Environment,
): readonly Analyzer[] {
  const build = typedLinterKey(headPolicy, environment);
  if (build === undefined) {
    return analyzers;
  }
  return analyzers.map((analyzer) =>
    analyzer.name.startsWith(LINT_ANALYZERS) ? withBuild(analyzer, build) : analyzer,
  );
}

/**
 * Keys the results of the checks that ask tsrs on the tsrs build, so a new tsrs reruns them, and those of the
 * lint checks on the linter inside it when that one is chosen. With another compiler it sizes the checks for
 * that one.
 */
export function applyCompilerVersion<Analyzer extends AnalyzerBody>(
  configured: readonly Analyzer[],
  headPolicy: unknown,
  environment: Environment,
): readonly Analyzer[] {
  const analyzers = withLinterBuild(configured, headPolicy, environment);
  if (compilerOf(headPolicy, environment) !== 'tsrs') {
    return analyzers.map((analyzer) =>
      analyzer.memoryScale === undefined
        ? analyzer
        : withoutTypecheckCarrier(withOtherCompilerSizes(analyzer, environment)),
    );
  }
  const build = tsrsBuild(environment);
  return analyzers.map((analyzer) =>
    readsCompiler(analyzer) ? withBuild(analyzer, build) : analyzer,
  );
}
