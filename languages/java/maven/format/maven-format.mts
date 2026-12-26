import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { type JavaFormatter, JAVA_FORMATTERS } from '../../adapters/style/jvm-formatters.mts';
import { skipWithoutJdk, sourceLevel, toolJava } from '../jdk/maven-jdk.mts';
import { FORMAT_SKIPPED } from '../../adapters/reporting/skips/skipped-tools.mts';
import { FORMAT_ERRORS, unreadFormatLines } from '../../adapters/reporting/format-findings.mts';
import { FORMAT_FILES } from '../../adapters/reporting/skips/refuted-formatter.mts';
import { runJava } from '../programs/java-command.mts';
import { JAVAC_EXPORTS, javaFiles } from '../maven-lint.mts';
import type { GeneratedLocation } from '../generated/generated-roots.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import type { ModuleTools } from '../typed/module-run.mts';
import { walkedRoots } from '../generated/walked-roots.mts';

type FormatOptions = Omit<ModuleTools, 'configs' | 'module'> & {
  readonly module: Pick<MavenModule, 'basedir' | 'sourceRoots' | 'testSourceRoots'> &
    GeneratedLocation & { readonly compiler?: unknown };
  readonly javaStyle?: string | undefined;
  readonly formatterFlags?: readonly string[] | undefined;
};

export function runFormat(options: FormatOptions): void {
  const { module } = options;
  const report = path.join(options.reportDir, 'format.txt');
  writeFileSync(path.join(options.reportDir, FORMAT_ERRORS), '');
  writeFileSync(path.join(options.reportDir, FORMAT_FILES), '0');
  const roots = [...module.sourceRoots, ...module.testSourceRoots];
  const files = javaFiles(walkedRoots(module, roots));
  const formatter = JAVA_FORMATTERS[options.javaStyle ?? 'google'];
  if (files.length === 0 || formatter === undefined) {
    writeFileSync(report, '');
    return;
  }
  const placeholders = { 'format.txt': '' };
  skipWithoutJdk({ reportDir: options.reportDir, file: FORMAT_SKIPPED, placeholders }, () => {
    const result = runFormatter(options, { formatter, files });
    writeFileSync(report, result.stdout);
    writeFileSync(path.join(options.reportDir, FORMAT_FILES), String(files.length));
    const unread = unreadFormatLines(result.stderr, files);
    writeFileSync(path.join(options.reportDir, FORMAT_ERRORS), (unread ?? []).join('\n'));
  });
}

function runFormatter(
  options: FormatOptions,
  { formatter, files }: { readonly formatter: JavaFormatter; readonly files: readonly string[] },
): ReturnType<typeof runJava> {
  const { module, tools, environment, formatterFlags = [], spawn, timeoutMs } = options;
  const { tool, classpath, mainClass, flags } = formatter;
  return runJava({
    java: toolJava({ tool, level: sourceLevel(module.compiler), environment }),
    tool,
    classpath: tools[classpath],
    jvmArgs: JAVAC_EXPORTS,
    mainClass,
    args: [...flags, ...formatterFlags, '--dry-run', ...files],
    cwd: module.basedir,
    accept: ({ status, stderr }) => status === 0 || unreadFormatLines(stderr, files) !== undefined,
    spawn,
    timeoutMs,
  });
}
