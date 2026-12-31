import {
  gradleDesignFindings,
  mavenDesignFindings,
} from '../../../adapters/design/design-modules.mts';
import type { DesignModule } from '../../../adapters/design/producer/design-facts.mts';
import { runKotlinDuplicates } from '../../../adapters/kotlin/kotlin-duplicates.mts';
import { runJavaDuplicates } from '../../../adapters/metrics/java-duplicates.mts';
import { readSpringConfigFindings } from '../../../adapters/spring/java-spring.mts';
import type { SpringConfigOptions } from '../../../adapters/spring/typed/spring-types.mts';
import type { JavaRunOptions } from '../../../adapters/typed/java-run-options.mts';
import { type JavaPolicy } from '../../../adapters/typed/java-values.mts';
import { type ErrorProneInputs, errorProneByReport } from './error-prone-part.mts';
import { classUseFindings, type ReportProject } from '../../typed/project-wide-views.mts';

export type Surroundings = Pick<JavaRunOptions, 'environment' | 'spawn'>;
type Located = { readonly projectRoot: string };
type Policed = Located & { readonly policy: JavaPolicy | undefined };
export type AfterBuildInputs = {
  readonly duplicates: Policed & { readonly reportRoot: string; readonly manifest: unknown };
  readonly 'gradle-design': Policed & {
    readonly modules: readonly DesignModule[];
    readonly reportBase: string;
  };
  readonly 'maven-design': Policed & { readonly moduleDirs: readonly string[] };
  readonly 'error-prone': ErrorProneInputs;
  readonly spring: Located & { readonly options: SpringConfigOptions };
  readonly 'class-uses': Located & {
    readonly projects: readonly ReportProject[];
    readonly unseenModules: boolean;
  };
};
export type AfterBuildPart = keyof AfterBuildInputs;

function writeDuplicates(
  { projectRoot, policy, reportRoot, manifest }: AfterBuildInputs['duplicates'],
  { environment }: Surroundings,
): boolean {
  const duplicates = {
    reportRoot,
    manifest,
    skippedFolders: policy?.duplicateSkippedFolders,
    analyzeGeneratedSources: policy?.analyzeGeneratedSources === true,
    environment,
  };
  runJavaDuplicates(projectRoot, duplicates);
  if (policy?.preset === 'kotlin') {
    runKotlinDuplicates(projectRoot, duplicates);
  }
  return true;
}

export const AFTER_BUILD_PARTS: {
  readonly [Part in AfterBuildPart]: (
    inputs: AfterBuildInputs[Part],
    surroundings: Surroundings,
  ) => unknown;
} = {
  duplicates: writeDuplicates,
  'gradle-design': ({ projectRoot, policy, modules, reportBase }, surroundings) =>
    gradleDesignFindings({
      projectRoot,
      modules,
      options: { ...surroundings, policy },
      reportBase,
    }),
  'maven-design': ({ projectRoot, policy, moduleDirs }, surroundings) =>
    mavenDesignFindings(projectRoot, moduleDirs, { ...surroundings, policy }),
  'error-prone': errorProneByReport,
  spring: ({ projectRoot, options }) => readSpringConfigFindings(projectRoot, options),
  'class-uses': ({ projectRoot, ...options }) => classUseFindings(projectRoot, options),
};
