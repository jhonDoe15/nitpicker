import { existsSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import type { ToolClasspaths } from '../typed/kotlin-types.mts';

type LaunchModule = {
  readonly sourceRoots: readonly string[];
  readonly outputDirectory: string;
};
type LaunchOptions = {
  readonly module: LaunchModule;
  readonly report: string;
  readonly tools: ToolClasspaths;
  readonly settings: readonly string[];
  readonly engine?: readonly string[];
  readonly auxClasspathFile?: string | undefined;
  readonly targets?: readonly string[];
};
type SpotbugsLaunch = {
  readonly jvmArgs: readonly string[];
  readonly args: readonly string[];
};

const SECURITY_DIRECTORY = path.join(GRADLE_DIRECTORY, 'security');
const SINK_FILES: Readonly<Record<string, readonly (readonly [string, string])[]>> = {
  SqlInjectionDetector: [
    ['jakarta-sinks.txt', 'SQL_INJECTION_JPA'],
    ['spring-jdbc-sinks.txt', 'SQL_INJECTION_SPRING_JDBC'],
  ],
  PathTraversalDetector: [['path-sinks.txt', 'PATH_TRAVERSAL_IN']],
};

export function spotbugsLaunch({
  module,
  report,
  tools,
  settings,
  engine = [],
  auxClasspathFile,
  targets = [module.outputDirectory],
}: LaunchOptions): SpotbugsLaunch {
  return {
    jvmArgs: Object.entries(SINK_FILES).map(([detector, sinks]) => {
      const value = sinks
        .map(([file, type]) => `${path.join(SECURITY_DIRECTORY, file)}|${type}`)
        .join(path.delimiter);
      return `-Dfindsecbugs.injection.customconfigfile.${detector}=${value}`;
    }),
    args: [
      ...settings,
      '-sarif',
      '-pluginList',
      (tools['spotbugsPlugins'] ?? []).join(path.delimiter),
      ...engine,
      '-exclude',
      path.join(SECURITY_DIRECTORY, 'exclude.xml'),
      '-output',
      report,
      '-sourcepath',
      module.sourceRoots.filter((root) => existsSync(root)).join(path.delimiter),
      ...(auxClasspathFile === undefined ? [] : ['-auxclasspathFromFile', auxClasspathFile]),
      ...targets,
    ],
  };
}
