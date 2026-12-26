import type { CycleFeatures } from '../../guards/typed/cycle-types.mts';
import type { JavaManifest } from './java-manifest.mts';
import type { CouplingProject } from '../../adapters/metrics/java-coupling-types.mts';
import { parseJdeps } from '../../adapters/metrics/java-coupling.mts';
import { readNeedlessPublicTypeFindings } from '../../adapters/review-rules/needless-public/needless-public-types.mts';
import { readUnusedClassFindings } from '../../adapters/review-rules/unused-class/unused-classes.mts';
import { readDuplicateClassFindings } from '../../adapters/review-rules/duplicate-class/duplicate-classes.mts';
import { wholeBuild } from '../../adapters/review-rules/whole-build/whole-build.mts';
import {
  readCompleteProjects,
  readTestOnlyClassFindings,
} from '../../adapters/review-rules/test-only/test-only-classes.mts';
import {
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
export type KotlinNodes = {
  readonly moduleOf: Map<string, string>;
  readonly fileOf: Map<string, string>;
};
export type Cycles = CycleFeatures & {
  readonly classes?: readonly { qualifier: string; name: string; file: string }[];
};
export type JdeEdge = { readonly source: string; readonly target: string };

export type ProjectClasses = ReportProject & { readonly classes: string[] };
export type Declared = ReadonlyMap<string, string[]>;
export type CouplingRun = {
  readonly projects: readonly ReportProject[];
  readonly mergedRoot: string;
  readonly manifest: JavaManifest;
  readonly kotlin: boolean;
  readonly layout: unknown;
  readonly features: CouplingProject['features'];
};
export type WideRun = {
  readonly projects: readonly ReportProject[];
  readonly mergedRoot: string;
  readonly manifest: JavaManifest;
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
  readonly classUses?: (() => unknown) | undefined;
};
export function jdepsEdges(text: string): JdeEdge[] {
  return parseJdeps(text).map(({ source, target }) => ({ source, target }));
}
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
