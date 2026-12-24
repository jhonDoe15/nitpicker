import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync } from 'node:fs';
import path from 'node:path';
import { jscpdVersion } from '../../../core/tooling/jscpd/run-jscpd.mts';
import { JAVA_TOOLS } from '../catalog/gradle-presets.mts';
import { DOC_COMMENT_TOOL } from './doc-comments/doc-comment-findings.mts';
import { INIT_SCRIPT, JAVA_BUILD_TOOLS, readPinnedTools } from '../catalog/java-build.mts';
import { importClosure } from '../../../shared/import-closure.mts';
import { javaExecutionBudget } from './java-runner.mts';
import { BUILD_TIMEOUT_SCALE } from './gradle-wrapper/gradle-budget.mts';
import { COMPILE_ERROR_TOOL } from '../../../shared/rules/finding-parts.mts';
import { javaCommand } from '../maven/maven-command.mts';
import { JVM_NOISE } from '../../../shared/messages/jvm/jvm-noise.mts';
import { mutationScopeArguments } from '../../../core/tooling/runner-arguments.mts';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import { changedTestsKey } from '../builds/change-scope/tested-sources.mts';
import { fieldsOf, textOf } from '../../../shared/values/readers.mts';
import type { JavaSpawn } from './typed/java-values.mts';
import { mutationScopeOf } from '../../../core/scope/mutation-scope.mts';

type InvocationContext = {
  readonly projectRoot: string;
  readonly toolRoot: string;
  readonly mutationScope?: unknown;
};
type Invocation = { readonly command: string; readonly args: string[]; readonly cwd: string };
type JavaAnalyzer = {
  readonly name: string;
  readonly publishesModuleImports: boolean;
  readonly switchableParts: readonly string[];
  readonly version: string;
  readonly resolveVersion: () => string;
  readonly configurationHash: string;
  readonly exclusions: readonly string[];
  readonly reportedTools: readonly string[];
  readonly timeoutMs: number;
  readonly timeoutScale: typeof BUILD_TIMEOUT_SCALE;
  readonly comparisonKey: unknown;
  readonly inputs: unknown;
  readonly createInvocation: (context: InvocationContext) => Invocation;
};

const sourcePath: (file: string) => string = checkoutModulePath;
const closureOf: (files: readonly string[], root: string) => Map<string, string> = importClosure;
const javaBinary: (name: string) => string = javaCommand;
import { HEAD_TESTS_TOOL } from './red-base/tests-failed.mts';
import { CUSTOM_RULES_ANALYZER } from '../../../shared/custom-rules/settings.mts';
import { EXECUTION_INPUTS } from '../../../shared/input-sets/inputs.mts';
import { present } from '../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const packageRoot = path.resolve(import.meta.dirname, '../../..');
const runnerPath = sourcePath(path.join(import.meta.dirname, 'java-runner.mjs'));
const ENTRY_FILES = [
  'languages/java/adapters/java-analyzer.mjs',
  'languages/java/adapters/java-runner.mjs',
];
<<<<<<< HEAD
const ARCHUNIT_DIRECTORY = 'languages/java/gradle/archunit';
const KOTLIN_PSI_DIRECTORY = 'languages/java/gradle/kotlin-psi';
const DESIGN_DIRECTORY = 'languages/java/gradle/design';
const HOST_DIRECTORY = 'languages/java/gradle/host';
const ERROR_PRONE_DIRECTORY = 'languages/java/gradle/errorprone/report';
=======
const PROGRAM_DIRECTORIES = [
  'languages/java/gradle/kotlin-psi',
  'languages/java/gradle/archunit',
  'languages/java/gradle/design',
  'languages/java/gradle/host',
  'languages/java/gradle/structure',
];
>>>>>>> origin/integration
const RESOURCE_FILES = [
  'languages/java/adapters/gradle-wrapper/gradle-supervisor.mjs',
  'languages/java/gradle/nitpicker.init.gradle',
  'languages/java/gradle/checkstyle-suppressions.xml',
  'languages/java/gradle/checkstyle-suppressions-unformatted.xml',
  'languages/java/gradle/checkstyle-suppressions-spring.xml',
  'languages/java/gradle/pmd-ruleset.xml',
  'languages/java/gradle/pmd-main-ruleset.xml',
  'languages/java/gradle/spring-ruleset.xml',
  'languages/java/gradle/reactor-ruleset.xml',
  'languages/java/gradle/rules/checkstyle-all.xml',
  'languages/java/gradle/rules/checkstyle-main.xml',
  'languages/java/gradle/rules/forbidden-apis.txt',
  'languages/java/gradle/rules/guards-ruleset.xml',
  'languages/java/gradle/rules/test-honesty-ruleset.xml',
  'languages/java/gradle/tasks/cpd-task.gradle',
  'languages/java/gradle/tasks/dependency-tasks.gradle',
  'languages/java/gradle/tasks/lint-capture.gradle',
  'languages/java/gradle/tasks/lint-tasks.gradle',
  'languages/java/gradle/tasks/tool-host.gradle',
  'languages/java/gradle/tasks/node-calls.gradle',
  'languages/java/builds/host/calls/node-calls.mjs',
  'languages/java/gradle/tasks/tool-jdk.gradle',
  'languages/java/builds/host/gradle/host-job.mjs',
  'languages/java/gradle/tasks/analysis/effects-task.gradle',
  'languages/java/gradle/tasks/analysis/index-task.gradle',
  'languages/java/gradle/tasks/analysis/runtime-modules.gradle',
  'languages/java/gradle/tasks/engine/engine-families.gradle',
  'languages/java/gradle/review/review-plan.gradle',
  'languages/java/builds/write-rules/write-rules.mjs',
  'languages/java/builds/tools/tool-commands.json',
  'languages/java/builds/rulesets/engine/marks/context-marks.json',
  'languages/java/builds/tools/tool-commands.mjs',
  'languages/java/adapters/gradle-reports/gradle-guards.mjs',
  'languages/java/gradle/pmd-test-ruleset.xml',
  'languages/java/gradle/spring-test-ruleset.xml',
  'languages/java/gradle/security/exclude.xml',
  'languages/java/gradle/security/low-priority.xml',
  'languages/java/gradle/security/jakarta-sinks.txt',
  'languages/java/gradle/security/path-sinks.txt',
  'languages/java/gradle/security/spring-jdbc-sinks.txt',
  'languages/java/gradle/StructureMetrics.java',
  'languages/java/gradle/CpdReport.java',
  'languages/java/gradle/errorprone/error-prone.gradle',
  'languages/java/gradle/pit/pit-scope.gradle',
  'languages/java/gradle/pit/pit-process.gradle',
  'languages/java/gradle/affected/affected-projects.gradle',
  'languages/java/gradle/state/untracked-tasks.gradle',
  'languages/java/gradle/pit/pit-retry.gradle',
  'languages/java/gradle/pit/pit-task.gradle',
  'languages/java/gradle/kotlin/kotlin-detekt.gradle',
  'languages/java/gradle/kotlin/kotlin-format.gradle',
  'languages/java/gradle/kotlin/kotlin-lint.gradle',
  'languages/java/gradle/kotlin/kotlin-multiplatform-tests.gradle',
  'languages/java/gradle/kotlin/kotlin-source-modules.gradle',
  'languages/java/gradle/errorprone/checks.json',
  'languages/java/adapters/overlaps/overlap-pairs.json',
  'languages/java/gradle/generated/generated-roots.gradle',
  'languages/java/gradle/generated/generated-roots.json',
  'languages/java/gradle/generated/GeneratedClasses.java',
  'languages/java/detekt/nitpicker-detekt.yml',
  'languages/java/detekt/detekt-validation.yml',
  'languages/java/messages/pmd.json',
  'languages/java/messages/checkstyle.json',
  'languages/java/messages/spotbugs.json',
];

function javaSources(directory: string): string[] {
  return readdirSync(path.join(packageRoot, directory), { recursive: true, encoding: 'utf8' })
    .filter((entry) => entry.endsWith('.java'))
    .map((entry) => `${directory}/${entry.replaceAll(path.sep, '/')}`);
}

function configurationContents(): Map<string, string> {
<<<<<<< HEAD
  const kotlinPsi = readdirSync(path.join(packageRoot, KOTLIN_PSI_DIRECTORY), {
    recursive: true,
    encoding: 'utf8',
  });
  const archunit = readdirSync(path.join(packageRoot, ARCHUNIT_DIRECTORY), {
    recursive: true,
    encoding: 'utf8',
  });
  const design = readdirSync(path.join(packageRoot, DESIGN_DIRECTORY), {
    recursive: true,
    encoding: 'utf8',
  });
  const host = readdirSync(path.join(packageRoot, HOST_DIRECTORY), {
    recursive: true,
    encoding: 'utf8',
  });
  const errorProne = readdirSync(path.join(packageRoot, ERROR_PRONE_DIRECTORY), {
    recursive: true,
    encoding: 'utf8',
  });
  return closureOf(
    [
      ...ENTRY_FILES,
      ...RESOURCE_FILES,
      ...javaSources(KOTLIN_PSI_DIRECTORY, kotlinPsi),
      ...javaSources(ARCHUNIT_DIRECTORY, archunit),
      ...javaSources(DESIGN_DIRECTORY, design),
      ...javaSources(HOST_DIRECTORY, host),
      ...javaSources(ERROR_PRONE_DIRECTORY, errorProne),
    ],
=======
  return closureOf(
    [...ENTRY_FILES, ...RESOURCE_FILES, ...PROGRAM_DIRECTORIES.flatMap(javaSources)],
>>>>>>> origin/integration
    packageRoot,
  );
}

export function configurationFiles(): string[] {
  return [...configurationContents().keys()].sort();
}

function readPinnedVersions(initScript: string = INIT_SCRIPT): string {
  const pinned = readPinnedTools(initScript);
  const versions = Object.entries(fieldsOf(pinned)).map(
    ([name, version]) => `${name}@${textOf(version)}`,
  );
  const jscpd = jscpdVersion();
  return [...versions, `jscpd@${textOf(jscpd)}`].join(';');
}

export function javaRuntimeVersion(spawn: JavaSpawn = spawnSync): string {
  const java = javaBinary('java');
  const result = spawn(java, ['-version'], { encoding: 'utf8', timeout: 60_000 });
  if (result.status !== 0) {
    return `jdk:unavailable(${java})`;
  }
  const lines = `${result.stderr}${result.stdout}`
    .split(/\r?\n/u)
    .filter((line) => line.length > 0 && !JVM_NOISE.test(line));
  return `jdk:${lines.join(' | ')}`;
}

function hashConfiguration(): string {
  const hash = createHash('sha256');
  const contents = configurationContents();
  for (const relativePath of [...contents.keys()].sort()) {
    hash.update(`${relativePath}\0`);
    hash.update(present(contents.get(relativePath)));
    hash.update('\0');
  }
  return hash.digest('hex');
}

const KOTLIN_TOOLS = ['detekt', 'ktlint', 'ktfmt', 'kotlin-source', 'kotlinc'];
const JVM_ANALYZER_TOOLS = [
  ...JAVA_TOOLS,
  DOC_COMMENT_TOOL,
  COMPILE_ERROR_TOOL,
  HEAD_TESTS_TOOL,
  CUSTOM_RULES_ANALYZER,
  ...JAVA_BUILD_TOOLS,
];

export function createJavaAnalyzer({ kotlin = false } = {}): JavaAnalyzer {
  const budget = javaExecutionBudget();
  let runtimeVersion: string | undefined;
  return {
    name: kotlin ? 'kotlin' : 'java',
    inputs: EXECUTION_INPUTS,
    publishesModuleImports: true,
    switchableParts: ['mutation'],
    version: readPinnedVersions(),
    resolveVersion: () => {
      runtimeVersion ??= javaRuntimeVersion();
      return `${readPinnedVersions()};${runtimeVersion}`;
    },
    configurationHash: hashConfiguration(),
    exclusions: [],
    reportedTools: kotlin ? [...JVM_ANALYZER_TOOLS, ...KOTLIN_TOOLS] : JVM_ANALYZER_TOOLS,
    timeoutMs: budget.analyzerTimeoutMs,
    timeoutScale: BUILD_TIMEOUT_SCALE,
    comparisonKey: changedTestsKey,
    createInvocation({ projectRoot, toolRoot, mutationScope }) {
      return {
        command: process.execPath,
        args: [
          runnerPath,
          '--project-root',
          projectRoot,
          ...(kotlin ? ['--preset', 'kotlin'] : []),
          ...mutationScopeArguments(mutationScopeOf(mutationScope)),
        ],
        cwd: toolRoot,
      };
    },
  };
}
