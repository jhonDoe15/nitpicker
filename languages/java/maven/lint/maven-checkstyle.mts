import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import {
  formattingOf,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  suppressionsFile,
  withGuardChecks,
} from '../../builds/checkstyle/checkstyle-config.mts';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { layerCheckstyle } from '../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import { CHECKSTYLE_SKIPPED } from '../../adapters/reporting/skips/skipped-tools.mts';
import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import { readZip } from '../../../../shared/archives/zip-entries.mts';
import { fieldOf, fieldsOf, optionalText, textOf } from '../../../../shared/values/readers.mts';
import { skipStepsWithoutJdk, toolJava } from '../jdk/maven-jdk.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { SourceModule } from '../compile-sets/compiler-types.mts';
import { runJava } from '../programs/java-command.mts';
import type { ToolClasspaths } from '../typed/kotlin-types.mts';
import { withoutExcluded } from '../compile-sets/answered-sets.mts';
import { sourceFiles } from './java-files.mts';
import { lintedRoots } from '../generated/walked-roots.mts';
import { checkstyleSteps } from '../../builds/checkstyle/checkstyle-engine.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { hasCheckstyleReport, mergeReports } from '../../builds/checkstyle/checkstyle-xml.mts';

type CheckstyleSetup = { readonly config: string; readonly properties: string };
type EngineSetup = CheckstyleSetup & {
  readonly bundled: string;
  readonly guards: readonly string[];
  readonly suppressions: string;
  readonly configFolder: string;
};
type CheckstyleOptions = {
  readonly module: SourceModule;
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly configs: unknown;
  readonly pinned: PinnedTools;
  readonly style: unknown;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly environment: JavaEnvironment;
};
type SetupFiles = {
  readonly directory: string;
  readonly nitpickerConfig: string;
  readonly project?: string | undefined;
  readonly projectWins: boolean;
  readonly suppressions?: string;
};
type ReportRequest = Pick<
  CheckstyleOptions,
  'module' | 'tools' | 'spawn' | 'timeoutMs' | 'environment'
> & {
  readonly setup: EngineSetup;
  readonly pinned: PinnedTools;
  readonly configs: unknown;
  readonly roots: readonly string[];
  readonly report: string;
  readonly always: boolean;
};

const LAYOUT_SUPPRESSIONS = 'checkstyle-suppressions.xml';
const TOOL = 'Checkstyle';
const CHECKSTYLE = 'checkstyle';
const CHECKSTYLE_XML = 'checkstyle.xml';
const GOOGLE_CHECKS = 'google_checks.xml';

function bundledGoogleChecks(checkstyleJar: string | undefined): string {
  const text = checkstyleJar === undefined ? undefined : readZip(checkstyleJar).text(GOOGLE_CHECKS);
  if (text === undefined) {
    throw new Error(`could not read ${GOOGLE_CHECKS} from ${String(checkstyleJar)}`);
  }
  return text;
}

function propertiesLine(name: string, value: string): string {
  return `${name}=${value.replaceAll('\\', '\\\\')}`;
}

function checkstyleSetup(
  { reportDir, tools, configs, pinned, style }: CheckstyleOptions,
  test: boolean,
): EngineSetup {
  const jar = (tools[CHECKSTYLE] ?? []).find(
    (entry) => path.basename(entry) === `checkstyle-${String(pinned['checkstyle'])}.jar`,
  );
  const google = bundledGoogleChecks(jar);
  const bundled = textOf(nitpickerCheckstyleConfig(google));
  const formatting = formattingOf(fieldOf(style, 'javaStyle'));
  const unformatted = formatting === 'unformatted';
  const declared = fieldsOf(fieldOf(configs, CHECKSTYLE));
  const directory = path.join(reportDir, test ? 'checkstyle-test-config' : 'checkstyle-config');
  const guards = ['checkstyle-all.xml', ...(test ? [] : ['checkstyle-main.xml'])];
  const project = optionalText(declared['project']);
  const setup = writeCheckstyleSetup({
    directory,
    nitpickerConfig: textOf(
      withGuardChecks(
        reportingCheckstyleConfig(
          unformatted ? unformattedCheckstyle(bundled, fieldOf(style, 'indentation')) : bundled,
          formatting,
        ),
        guards,
      ),
    ),
    suppressions: suppressionsFile(formatting),
    project,
    projectWins: declared['projectWins'] !== false,
  });
  const bundledFile = path.join(directory, GOOGLE_CHECKS);
  writeFileSync(bundledFile, google);
  return {
    ...setup,
    bundled: bundledFile,
    guards,
    suppressions: path.join(GRADLE_DIRECTORY, suppressionsFile(formatting)),
    configFolder: project === undefined ? '' : path.dirname(project),
  };
}

export function writeCheckstyleSetup({
  directory,
  nitpickerConfig,
  project,
  projectWins,
  suppressions = LAYOUT_SUPPRESSIONS,
}: SetupFiles): CheckstyleSetup {
  mkdirSync(directory, { recursive: true });
  const config = path.join(directory, CHECKSTYLE_XML);
  writeFileSync(
    config,
    project === undefined
      ? nitpickerConfig
      : layerCheckstyle({
          nitpickerText: nitpickerConfig,
          projectText: readFileSync(project, 'utf8'),
          projectWins,
        }),
  );
  const properties = path.join(directory, 'checkstyle.properties');
  writeFileSync(
    properties,
    [
      ...(project === undefined ? [] : [propertiesLine('config_loc', path.dirname(project))]),
      propertiesLine(
        'org.checkstyle.google.suppressionfilter.config',
        path.join(GRADLE_DIRECTORY, suppressions),
      ),
    ].join('\n'),
  );
  return { config, properties };
}

function emptyReport(pinned: PinnedTools): string {
  return `<checkstyle version="${String(pinned['checkstyle'])}"></checkstyle>`;
}

function* checkstyleReport(options: ReportRequest): EngineSteps<void> {
  const {
    module,
    configs,
    setup,
    tools,
    pinned,
    roots,
    report,
    always,
    spawn,
    timeoutMs,
    environment,
  } = options;
  const files = withoutExcluded(module, sourceFiles(module, roots, configs));
  if (files.length === 0) {
    if (always) {
      writeFileSync(report, emptyReport(pinned));
    }
    return;
  }
  const left = yield* leftByEngine(options, files);
  if (left?.length === 0) {
    copyFileSync(engineReportOf(setup), report);
    return;
  }
  rmSync(report, { force: true });
  runJava({
    java: toolJava({ tool: TOOL, spawn, environment }),
    tool: TOOL,
    classpath: tools[CHECKSTYLE],
    mainClass: 'com.puppycrawl.tools.checkstyle.Main',
    args: [
      '-c',
      existsSync(leftConfigOf(setup)) ? leftConfigOf(setup) : setup.config,
      '-p',
      setup.properties,
      '-f',
      'xml',
      '-o',
      report,
      ...(left ?? files),
    ],
    cwd: module.basedir,
    accept: () => hasCheckstyleReport(report),
    spawn,
    timeoutMs,
  });
  if (left !== undefined) {
    mergeReports(report, engineReportOf(setup));
  }
}

function engineReportOf(setup: EngineSetup): string {
  return path.join(path.dirname(setup.config), 'checkstyle-engine.xml');
}

function leftConfigOf(setup: EngineSetup): string {
  return path.join(path.dirname(setup.config), 'checkstyle-left.xml');
}

function* leftByEngine(
  { module, setup, pinned, environment }: ReportRequest,
  files: readonly string[],
): EngineSteps<string[] | undefined> {
  const directory = path.dirname(setup.config);
  const list = path.join(directory, 'files.txt');
  const absolute = files.map((file) => path.resolve(module.basedir, file));
  writeFileSync(list, absolute.join('\n'));
  const left = yield* checkstyleSteps(
    {
      config: setup.config,
      bundled: setup.bundled,
      guards: setup.guards,
      files: list,
      engineReport: engineReportOf(setup),
      left: path.join(directory, 'left.txt'),
      leftConfig: leftConfigOf(setup),
      version: String(pinned['checkstyle']),
      suppressions: setup.suppressions,
      configFolder: setup.configFolder,
    },
    environment,
  );
  if (left === undefined) {
    return undefined;
  }
  const kept = new Set(left);
  return files.filter((file) => kept.has(path.resolve(module.basedir, file)));
}

function* checkstyleSetReport(options: CheckstyleOptions, test: boolean): EngineSteps<void> {
  const { module, reportDir, tools, pinned, spawn, timeoutMs, environment } = options;
  const roots = test ? module.testSourceRoots : module.sourceRoots;
  yield* checkstyleReport({
    module,
    tools,
    pinned,
    spawn,
    timeoutMs,
    environment,
    setup: checkstyleSetup(options, test),
    configs: options.configs,
    roots: lintedRoots(module, roots, options.configs),
    report: path.join(reportDir, test ? 'checkstyle-test.xml' : CHECKSTYLE_XML),
    always: !test,
  });
}

function skippedWithoutJdk(
  { reportDir, pinned }: CheckstyleOptions,
  steps: EngineSteps<void>,
): EngineSteps<void> {
  return skipStepsWithoutJdk(
    {
      reportDir,
      file: CHECKSTYLE_SKIPPED,
      placeholders: { [CHECKSTYLE_XML]: emptyReport(pinned) },
    },
    steps,
  );
}

function* bothReports(options: CheckstyleOptions): EngineSteps<void> {
  yield* checkstyleSetReport(options, false);
  yield* checkstyleSetReport(options, true);
}

/** The main report, then the test report, as steps: the test report is not written once the main one failed. */
export function checkstyleTask(options: CheckstyleOptions): EngineSteps<void> {
  return skippedWithoutJdk(options, bothReports(options));
}

export function runCheckstyle(options: CheckstyleOptions): void {
  runSteps(checkstyleTask(options));
}
