import type { StyleFile } from '../../adapters/kotlin/typed/kotlin-tool-types.mts';
import type { kotlinFormatAdvice } from '../../adapters/kotlin/style/kotlin-format-advice.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import type { JdkRequirements, ToolchainContext } from './toolchain-types.mts';

export type KotlinRoots = {
  readonly jdkToolchain: JdkRequirements | undefined;
  readonly allOpen: { readonly annotations: string[]; readonly presets: string[] };
  readonly sourceRoots: string[];
  readonly testSourceRoots: string[];
};

export type KotlinModule = {
  readonly basedir: string;
  readonly buildDirectory: string;
  readonly outputDirectory: string;
  readonly testOutputDirectory: string;
  readonly sourceRoots: readonly string[];
  readonly testSourceRoots: readonly string[];
  readonly kotlin: KotlinRoots;
};
export type ProjectModule = Omit<KotlinModule, 'kotlin'> & {
  readonly kotlin?: KotlinRoots | undefined;
};
export type ToolClasspaths = Readonly<Record<string, readonly string[] | undefined>>;

export function resolvedTool(tools: ToolClasspaths, name: string): readonly string[] {
  const classpath = tools[name];
  if (classpath === undefined) {
    throw new TypeError(`the ${name} tool classpath was not resolved`);
  }
  return classpath;
}
export type KotlinClasspaths = {
  readonly mainCompile: readonly string[];
  readonly testCompile: readonly string[];
};
export type KotlinOptions = {
  readonly projectRoot: string;
  readonly toolchains: ToolchainContext;
  readonly spawn: JavaSpawn | undefined;
  readonly timeoutMs: number | undefined;
  readonly psiClasses: string;
  readonly formatter: string;
  readonly ktfmtStyle: string | undefined;
  readonly ktfmtMaxWidth: string | undefined;
  readonly ktfmtEditorconfig: boolean;
  readonly style: StyleFile;
  readonly advice?: ReturnType<typeof kotlinFormatAdvice> | undefined;
  readonly detektLayers: readonly string[];
  readonly detektLists: string | undefined;
};
