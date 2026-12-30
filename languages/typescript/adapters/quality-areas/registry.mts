import type { AreaResult, QualityAreaOptions, TextOutput } from './typed/area-types.mts';

type AreaRunner = (
  options: QualityAreaOptions,
  output: TextOutput,
) => AreaResult | Promise<AreaResult>;

type LoadRunner = () => Promise<AreaRunner>;

export type LoadReport = () => Promise<(options: QualityAreaOptions) => Promise<string>>;

/** The areas whose report the engine writes. */
export const QUALITY_AREA_REPORTS: ReadonlyMap<string, LoadReport> = new Map<string, LoadReport>([
  ['coupling', async () => (await import('./runners/repository.mts')).couplingReport],
  ['test-runtime', async () => (await import('./runners/repository.mts')).testRuntimeReport],
]);

export const QUALITY_AREA_RUNNERS: ReadonlyMap<string, LoadRunner> = new Map<string, LoadRunner>([
  ['policy-tests', async () => (await import('./runners/tests.mts')).runPolicyTests],
  ['coding-standards', async () => (await import('./runners/repository.mts')).runCodingStandards],
  ['structure', async () => (await import('./runners/structure.mts')).runStructure],
  ['duplicates', async () => (await import('./runners/duplicates/duplicates.mts')).runDuplicates],
  ['dead-code', async () => (await import('./runners/dead-code.mts')).runDeadCode],
  ['coverage', async () => (await import('./runners/tests.mts')).runCoverage],
  ['crap', async () => (await import('./runners/tests.mts')).runCrap],
  ['test-console', async () => (await import('./runners/console/test-console.mts')).runTestConsole],
  ['mutation', async () => (await import('./runners/mutation.mts')).runMutation],
  [
    'custom-rules',
    async () => (await import('./runners/custom-rules/custom-rules.mts')).runCustomRules,
  ],
]);
