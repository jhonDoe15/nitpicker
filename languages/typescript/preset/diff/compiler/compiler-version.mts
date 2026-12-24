import { compilerOf, tsrsBuild } from '../../../adapters/typed-engine/compiler-binary.mts';
import { CUSTOM_RULES_ANALYZER } from '../../../../../shared/custom-rules/settings.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { withOtherCompilerSizes } from '../memory-scales.mts';
import type { AnalyzerBody } from '../typed/analyzer-types.mts';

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

/**
 * Keys the results of the checks that ask tsrs on the tsrs build, so a new tsrs reruns them. With another
 * compiler it sizes the checks for that one.
 */
export function applyCompilerVersion<Analyzer extends AnalyzerBody>(
  analyzers: readonly Analyzer[],
  headPolicy: unknown,
  environment: Environment,
): readonly Analyzer[] {
  if (compilerOf(headPolicy, environment) !== 'tsrs') {
    return analyzers.map((analyzer) =>
      analyzer.memoryScale === undefined ? analyzer : withOtherCompilerSizes(analyzer, environment),
    );
  }
  const build = tsrsBuild(environment);
  return analyzers.map((analyzer) =>
    readsCompiler(analyzer) ? withBuild(analyzer, build) : analyzer,
  );
}
