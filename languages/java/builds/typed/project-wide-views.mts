import type { CouplingFeatures } from '../../adapters/metrics/java-coupling-types.mts';
import { readCouplingFindings, parseJdeps } from '../../adapters/metrics/java-coupling.mts';
import { readFeatureGraph } from '../../adapters/features/feature-findings.mts';
import { kotlinModules, readKotlinMetrics } from '../../adapters/kotlin/kotlin-metrics.mts';
import { readJavaFileLimitFindings } from '../../adapters/metrics/java-structure.mts';
import { readCopiedConstantFindings } from '../../adapters/review-rules/copied-constants/copied-constants.mts';
import { readCopyPastedTestFindings } from '../../adapters/review-rules/copy-pasted-tests/copy-pasted-tests.mts';
import { readSpringContextFindings } from '../../adapters/review-rules/spring-contexts/spring-contexts.mts';
import { readFixedDelayFindings } from '../../adapters/review-rules/fixed-delays/fixed-delays.mts';
import { readMaxValueFindings } from '../../adapters/review-rules/max-value-sums/max-value-sums.mts';
import { readStringCallFindings } from '../../adapters/review-rules/string-calls/string-calls.mts';
import { readValueCheckFindings } from '../../adapters/review-rules/value-checks/value-checks.mts';
import { readMinedFindings } from '../../adapters/review-rules/mined/mined-rules.mts';
import { readMutatingMethodFindings } from '../../adapters/review-rules/mutating-methods/mutating-methods.mts';
import { delegateSkipsDefaultIn } from '../../adapters/review-rules/delegate-defaults/delegate-skips-default.mts';
import { hiddenInheritedFieldsIn } from '../../adapters/review-rules/hidden-fields/hidden-inherited-field.mts';
import { mainSourceTypes } from '../../adapters/review-rules/type-declarations/declarations.mts';
import { readNullFallThroughFindings } from '../../adapters/review-rules/null-fall-through/null-fall-through.mts';
import { readNullableReturnFindings } from '../../adapters/review-rules/nullable-returns/nullable-returns.mts';
import { readRoundTripFindings } from '../../adapters/review-rules/round-trips/round-trips.mts';
import { readSelfRecursionFindings } from '../../adapters/review-rules/self-recursion/self-recursion.mts';
import { readNeedlessPublicTypeFindings } from '../../adapters/review-rules/needless-public/needless-public-types.mts';
import { readUnusedClassFindings } from '../../adapters/review-rules/unused-class/unused-classes.mts';
import { readDuplicateClassFindings } from '../../adapters/review-rules/duplicate-class/duplicate-classes.mts';
import { wholeBuild } from '../../adapters/review-rules/whole-build/whole-build.mts';
import {
  readCompleteProjects,
  readTestOnlyClassFindings,
} from '../../adapters/review-rules/test-only/test-only-classes.mts';
import { readTestRuntimeFindings } from '../../adapters/test-runtime/test-runtime-findings.mts';
import { outerClass } from '../../ingest/class-names.mts';
import { inModule } from '../paths/module-path.mts';
import {
  callUntyped,
  findingsOf,
  type JavaFinding,
  type JavaPolicy,
} from '../../adapters/typed/java-values.mts';

export type ReportProject = {
  readonly reportRoot: string;
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
  readonly filePrefix?: string | undefined;
};
type Manifest = {
  readonly sourceRoots?: readonly string[];
  readonly kotlinSourceRoots?: readonly string[];
  readonly testSourceRoots?: readonly string[];
  readonly kotlinTestSourceRoots?: readonly string[];
  readonly kotlinExcludedFiles?: readonly string[];
  readonly resourceRoots?: readonly string[];
};
export type KotlinNodes = {
  readonly moduleOf: Map<string, string>;
  readonly fileOf: Map<string, string>;
};
export type Cycles = Readonly<Record<string, unknown>> & {
  readonly generatedFiles: ReadonlySet<string>;
  readonly classes?: readonly { qualifier: string; name: string; file: string }[];
};
export type JdeEdge = { readonly source: string; readonly target: string };
export type CouplingOptions = {
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
  readonly kotlin: KotlinNodes | undefined;
  readonly files: ReadonlyMap<string, string | undefined> | undefined;
  readonly otherLanguages: ReadonlyMap<string, string | undefined>;
  readonly layout: unknown;
  readonly features: CouplingFeatures | undefined;
};
type WideOptions = {
  readonly projects: readonly ReportProject[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};
type FeatureGraph = {
  readonly layout: unknown;
  readonly findings: JavaFinding[];
  readonly cycles: Cycles;
};
type FileLimits = {
  readonly manifest: Manifest;
  readonly kotlin: boolean;
  readonly policy: Readonly<Record<string, unknown>>;
};

export type ProjectClasses = ReportProject & { readonly classes: string[] };
export type Declared = ReadonlyMap<string, string[]>;
export type ModuleReport = {
  readonly reportRoot: string;
  readonly key: string;
  readonly dir: string;
  readonly manifest: Manifest;
};
export type CouplingRun = {
  readonly projects: readonly ReportProject[];
  readonly mergedRoot: string;
  readonly manifest: Manifest;
  readonly kotlin: boolean;
  readonly layout: unknown;
  readonly features: CouplingFeatures | undefined;
};
export type WideRun = {
  readonly projects: readonly ReportProject[];
  readonly mergedRoot: string;
  readonly manifest: Manifest;
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
  readonly classUses?: (() => unknown) | undefined;
};

export const inModuleOf: (modulePath: string | undefined, relativePath: string) => string =
  inModule;
export const outerClassOf: (className: string) => string = outerClass;
export function jdepsEdges(text: string): JdeEdge[] {
  return parseJdeps(text).map(({ source, target }) => ({ source, target }));
}
export const couplingFindingsOf: (reportRoot: string, options: CouplingOptions) => JavaFinding[] =
  readCouplingFindings;
type KotlinMetrics = Parameters<typeof kotlinModules>[0];
export const kotlinMetricsOf: (reportRoot: string) => KotlinMetrics = readKotlinMetrics;
export const kotlinNodesOf: (metrics: KotlinMetrics) => KotlinNodes = kotlinModules;
export const fileLimitFindings: (projectRoot: string, options: FileLimits) => JavaFinding[] =
  readJavaFileLimitFindings;
export const featureGraphOf: (
  projectRoot: string,
  options: Omit<WideOptions, 'policy'> & { readonly policy: Readonly<Record<string, unknown>> },
) => FeatureGraph = readFeatureGraph;
export function classUseFindings(
  projectRoot: string,
  options: { readonly projects: readonly ReportProject[]; readonly unseenModules: boolean },
): JavaFinding[] {
  const read = readCompleteProjects(options.projects);
  const build = wholeBuild(projectRoot, read);
  return [
    ...readTestOnlyClassFindings(projectRoot, options, read),
    ...readNeedlessPublicTypeFindings(projectRoot, options, build),
    ...readUnusedClassFindings(build, options),
    ...readDuplicateClassFindings(projectRoot, read),
  ];
}
export function classUsesOf(
  projectRoot: string,
  { projects, policy, classUses }: Pick<WideRun, 'projects' | 'policy' | 'classUses'>,
): JavaFinding[] {
  const unseenModules = policy['unseenModules'] === true;
  return classUses === undefined
    ? classUseFindings(projectRoot, { projects, unseenModules })
    : findingsOf(classUses());
}
export const testRuntimeFindings: (
  projectRoot: string,
  options: { readonly projects: readonly ReportProject[] },
) => JavaFinding[] = readTestRuntimeFindings;
export function roundTripFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readRoundTripFindings, projectRoot, options));
}
export function copiedConstantFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readCopiedConstantFindings, projectRoot, options));
}
export function copyPastedTestFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readCopyPastedTestFindings, projectRoot, options));
}
export function springContextFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readSpringContextFindings, projectRoot, options));
}
export function maxValueFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readMaxValueFindings, projectRoot, options));
}
export function stringCallFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readStringCallFindings, projectRoot, options));
}
export function valueCheckFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readValueCheckFindings, projectRoot, options));
}
export function minedFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readMinedFindings, projectRoot, options));
}
export function selfRecursionFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readSelfRecursionFindings, projectRoot, options));
}
export function nullFallThroughFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readNullFallThroughFindings, projectRoot, options));
}
export function nullableReturnFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readNullableReturnFindings, projectRoot, options));
}
export function fixedDelayFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readFixedDelayFindings, projectRoot, options));
}
export function mutatingMethodFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  return findingsOf(callUntyped(readMutatingMethodFindings, projectRoot, options));
}
export function hierarchyFindings(projectRoot: string, options: WideOptions): JavaFinding[] {
  const parsed = callUntyped(mainSourceTypes, projectRoot, options);
  return [
    ...findingsOf(callUntyped(delegateSkipsDefaultIn, parsed)),
    ...findingsOf(callUntyped(hiddenInheritedFieldsIn, parsed)),
  ];
}
