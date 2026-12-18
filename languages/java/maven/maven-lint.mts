import { writeGuardRulesets } from '../builds/rulesets/pmd-rulesets.mts';
import { guardCompiler } from './errorprone/maven-compiler.mts';
import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runJava } from './programs/java-command.mts';
import { type SourceModule, compilerOf } from './compile-sets/compiler-types.mts';
import { writeRulesets } from '../adapters/tool-config/pmd-wrappers.mts';
import { NITPICKER_RULESET } from '../adapters/tool-config/layer-files.mts';
import { type JavaSpawn, callUntyped } from '../adapters/typed/java-values.mts';
import { fieldOf, textOf, textsOf } from '../../../shared/values/readers.mts';
import type { Classpaths } from './typed/maven-values.mts';
import type { ToolClasspaths } from './typed/kotlin-types.mts';
import { javaFiles } from './lint/java-files.mts';
import { PMD_LOG } from '../adapters/reporting/sarif/processing/pmd-rule-crashes.mts';
import { handWrittenRoots } from './generated/generated-roots.mts';
import { EMPTY_SARIF } from './kotlin/tools/kotlin-files.mts';
import {
  pmdRulesetsWithEngine,
  withoutEngineReports,
} from '../builds/rulesets/engine/pmd-engine.mts';
import { pmdSafeRulesets } from '../builds/rulesets/engine/safe/pmd-safe.mts';
import { jdkHome } from './programs/jdk-home.mts';
import { customRulesOnEngine } from '../builds/custom-rules/custom-rules-engine.mts';

export { javaFiles } from './lint/java-files.mts';
export { runSpotbugs } from './security/spotbugs-run.mts';
export { runCheckstyle, writeCheckstyleSetup } from './lint/maven-checkstyle.mts';

type Execution = {
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
};
type PmdOptions = Execution & {
  readonly module: SourceModule & { readonly buildDirectory?: string };
  readonly classpaths: Pick<Classpaths, 'mainCompile' | 'testCompile'>;
  readonly configs: unknown;
  readonly spring: unknown;
  readonly springRules?: unknown;
  readonly reactor?: unknown;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};

export const JAVAC_EXPORTS = ['api', 'file', 'parser', 'tree', 'util', 'code'].map(
  (name) => `--add-exports=jdk.compiler/com.sun.tools.javac.${name}=ALL-UNNAMED`,
);

function writeAuxClasspath({
  module,
  reportDir,
  classpaths,
}: Pick<PmdOptions, 'module' | 'reportDir' | 'classpaths'>): string {
  const file = path.join(reportDir, 'pmd-aux-classpath.txt');
  const entries = new Set([
    ...classpaths.mainCompile,
    ...classpaths.testCompile,
    module.outputDirectory,
    module.testOutputDirectory,
  ]);
  writeFileSync(file, [...entries].filter((entry) => existsSync(entry)).join('\n'));
  return file;
}

const SUPPRESS_MARKER = 'NITPICKER-NO-INLINE-SUPPRESSION';
const PMD_JAVA_JAR = /(^|[\\/])pmd-java-[^\\/]*\.jar$/u;
const SPRING_DATA_JAR = /(^|[\\/])spring-data-(commons|jpa)-[^\\/]*\.jar$/u;

function pmdRulesets(
  context: Pick<
    PmdOptions,
    'module' | 'reportDir' | 'configs' | 'spring' | 'springRules' | 'reactor' | 'classpaths'
  >,
): { readonly rulesets: string[]; readonly project: string[]; readonly overlaid: string[] } {
  const { module, reportDir, classpaths, configs } = context;
  const springData =
    classpaths.mainCompile.length === 0 ||
    classpaths.mainCompile.some((entry) => SPRING_DATA_JAR.test(entry));
  const written = callUntyped(writeRulesets, { ...context, springData });
  const layers = fieldOf(written, 'layers');
  const project = textsOf([fieldOf(layers, 'project')].filter((file) => file !== undefined));
  return {
    project,
    overlaid: textsOf(fieldOf(layers, 'overlaid')),
    rulesets: textsOf([
      fieldOf(layers, 'nitpicker') ?? NITPICKER_RULESET,
      ...project,
      fieldOf(written, 'testsRuleset'),
      fieldOf(written, 'mainRuleset'),
      ...writeGuardRulesets({
        reportDir,
        testDirectories: handWrittenRoots(module, module.testSourceRoots, configs),
        compiler: guardCompiler(compilerOf(module.compiler)),
      }),
    ]),
  };
}

function rulesetsToRun(options: PmdOptions, files: { aux: string; dirs: string[] }): string[] {
  const { module, configs, reportDir, tools, environment } = options;
  const { rulesets, project, overlaid } = pmdRulesets(options);
  if (environment === undefined) {
    withoutEngineReports(reportDir);
    return pmdSafeRulesets(rulesets, reportDir);
  }
  const main = handWrittenRoots(module, module.sourceRoots, configs);
  const pmd = tools['pmd'] ?? [];
  return pmdRulesetsWithEngine(
    {
      reportDir,
      rulesets,
      project,
      overlaid,
      pmdClasspath: pmd,
      sources: files.dirs,
      auxClasspath: files.aux,
      pmdJar: pmd.find((entry) => PMD_JAVA_JAR.test(entry)) ?? '',
      javaHome: jdkHome(environment),
      suppressMarker: SUPPRESS_MARKER,
      mainSources: main.filter((root) => existsSync(root)),
    },
    environment,
  );
}

function pmdArguments(files: { report: string; rulesets: string[]; aux: string; dirs: string[] }) {
  return [
    'check',
    '--no-cache',
    '--no-progress',
    '--format',
    'sarif',
    '--report-file',
    files.report,
    '--rulesets',
    files.rulesets.join(','),
    '--aux-classpath',
    `file:${files.aux}`,
    '--suppress-marker',
    SUPPRESS_MARKER,
    '--dir',
    files.dirs.join(','),
  ];
}

function runCustomRules(options: PmdOptions, linted: readonly string[], aux: string): void {
  if (options.environment !== undefined) {
    customRulesOnEngine(
      {
        reportDir: options.reportDir,
        sources: linted,
        auxClasspath: aux,
        javaHome: jdkHome(options.environment),
      },
      options.environment,
    );
  }
}

function writeNothingFound(reportDir: string, report: string): void {
  writeFileSync(report, EMPTY_SARIF);
  writeFileSync(path.join(reportDir, PMD_LOG), '');
}

export function runPmd(options: PmdOptions): void {
  const { module, reportDir, tools, classpaths, configs, spawn, timeoutMs } = options;
  const report = path.join(reportDir, 'pmd.sarif');
  const linted = handWrittenRoots(
    module,
    [...module.sourceRoots, ...module.testSourceRoots],
    configs,
  ).filter((root) => existsSync(root));
  if (javaFiles(linted).length === 0) {
    withoutEngineReports(reportDir);
    writeFileSync(report, EMPTY_SARIF);
    return;
  }
  const aux = writeAuxClasspath({ module, reportDir, classpaths });
  runCustomRules(options, linted, aux);
  const rulesets = rulesetsToRun(options, { aux, dirs: linted });
  if (rulesets.length === 0) {
    writeNothingFound(reportDir, report);
    return;
  }
  const result = runJava({
    tool: 'PMD',
    classpath: tools['pmd'],
    mainClass: 'net.sourceforge.pmd.cli.PmdCli',
    args: pmdArguments({ report, rulesets, aux, dirs: linted }),
    cwd: module.basedir,
    accept: () => existsSync(report),
    spawn,
    timeoutMs,
  });
  writeFileSync(path.join(reportDir, PMD_LOG), textOf(fieldOf(result, 'stderr')));
}
