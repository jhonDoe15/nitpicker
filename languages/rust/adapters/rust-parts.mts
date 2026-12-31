import { coveredFunctions } from './test-coverage/llvm-cov-report.mts';
import { coverageFindings } from './test-coverage/coverage-findings.mts';
import { rustCrapFindings } from './test-coverage/rust-crap.mts';
import { cargoDeny } from './dependencies/cargo-deny.mts';
import { denyFindings } from './dependencies/deny-findings.mts';
import { cargoMachete, unusedDependencyFindings } from './dependencies/cargo-machete.mts';
import { runMutants } from './mutation/cargo-mutants.mts';
import { mutationFindings } from './mutation/mutant-findings.mts';
import {
  generatedRustPaths,
  isGeneratedRust,
  isTestLine,
  readRustSources,
} from './structure/rust-sources.mts';
import { runTests } from './tests/cargo-tests.mts';
import { inSharedBuild } from './tests/shared/shared-build.mts';
import { testFindings } from './tests/test-findings.mts';
import {
  RUST_DEPENDENCIES_ANALYZER_NAME,
  RUST_MUTATION_ANALYZER_NAME,
  RUST_TESTS_ANALYZER_NAME,
} from '../catalog/rust-config.mts';
import type {
  CargoWorkspace,
  FindingRow,
  RustContext,
  RustPolicy,
  RustSource,
} from './rust-types.mts';

type Part = (context: RustContext, workspace: CargoWorkspace, policy: RustPolicy) => FindingRow[];

function lineReader(sources: readonly RustSource[]) {
  const lines = new Map(sources.map((source) => [source.path, source.text.split(/\r?\n/u)]));
  function lineOf(file: string, line: number): string {
    return lines.get(file)?.[line - 1] ?? '';
  }
  return {
    lineOf,
    functionText: ({ file, start, end }: { file: string; start: number; end: number }) =>
      Array.from({ length: Math.max(0, end - start + 1) }, (_, offset) =>
        lineOf(file, start + offset),
      ).join('\n'),
  };
}

function productionCode(sources: readonly RustSource[]) {
  return ({ file, start }: { file: string; start: number }) =>
    sources.some(
      (source) => source.path === file && !isTestLine(source, start) && !isGeneratedRust(source),
    );
}

function tests(context: RustContext, workspace: CargoWorkspace, policy: RustPolicy): FindingRow[] {
  const testRun = inSharedBuild({ context, workspace }, (build) => runTests(build, workspace));
  const sources = readRustSources(context.projectRoot, context.environment);
  const { lineOf, functionText } = lineReader(sources);
  const functions =
    testRun.coverage === undefined
      ? []
      : coveredFunctions(testRun.coverage, { projectRoot: context.projectRoot, lineOf }).filter(
          productionCode(sources),
        );
  const { branchCoverage } = testRun;
  return [
    ...testFindings(
      {
        projectRoot: context.projectRoot,
        workspaceRoot: workspace.workspaceRoot,
        snapshot: context.snapshot,
        testSeconds: policy['testSeconds'],
      },
      { testRun, sources },
    ),
    ...coverageFindings(functions, { lineOf, branchCoverage }),
    ...rustCrapFindings(functions, {
      functionText,
      branchCoverage,
      limit: typeof policy['crapLimit'] === 'number' ? policy['crapLimit'] : undefined,
    }),
  ];
}

function mutation(
  context: RustContext,
  workspace: CargoWorkspace,
  policy: RustPolicy,
): FindingRow[] {
  if (context.snapshot === 'base' || policy['mutationOff'] === true) {
    return [];
  }
  const run = runMutants(context, workspace);
  const sources = readRustSources(context.projectRoot, context.environment);
  const { lineOf } = lineReader(sources);
  return mutationFindings(run, {
    projectRoot: context.projectRoot,
    workspaceRoot: workspace.workspaceRoot,
    lineOf,
    generated: generatedRustPaths(sources),
  });
}

function dependencies(context: RustContext, workspace: CargoWorkspace): FindingRow[] {
  return [
    ...denyFindings(cargoDeny(context, workspace), { snapshot: context, workspace }),
    ...unusedDependencyFindings(context.projectRoot, cargoMachete(context)),
  ];
}

export const RUST_PARTS: Readonly<Record<string, Part>> = {
  [RUST_TESTS_ANALYZER_NAME]: tests,
  [RUST_MUTATION_ANALYZER_NAME]: mutation,
  [RUST_DEPENDENCIES_ANALYZER_NAME]: dependencies,
};
