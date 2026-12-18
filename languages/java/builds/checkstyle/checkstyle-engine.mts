import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { isFile } from '../../../../shared/filesystem.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import {
  checkModules,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withCheckModules,
  withGuardChecks,
  type Formatting,
} from './checkstyle-config.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import { checkstyleXml, fileElements, type CheckstyleRow } from './checkstyle-xml.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';

export type CheckstyleEnginePlan = {
  readonly config: string;
  readonly bundled: string;
  readonly guards: readonly string[];
  readonly files: string;
  readonly engineReport: string;
  readonly left: string;
  readonly leftConfig: string;
  readonly version: string;
};

type CheckstyleShare = {
  readonly engine: string;
  readonly checkstyle: string | undefined;
};

const UNPARSED = 'CheckstyleUnparsed';
const CONFIG_MODULE = /<module name="([A-Za-z]+)"/gu;

function planText(plan: unknown, key: string): string {
  return textOf(fieldOf(plan, key));
}

export function checkstyleEnginePlanOf(plan: unknown): CheckstyleEnginePlan {
  return {
    config: planText(plan, 'config'),
    bundled: planText(plan, 'bundled'),
    guards: textsOf(fieldOf(plan, 'guards')),
    files: planText(plan, 'files'),
    engineReport: planText(plan, 'engineReport'),
    left: planText(plan, 'left'),
    leftConfig: planText(plan, 'leftConfig'),
    version: planText(plan, 'version'),
  };
}

const UNFORMATTED_INDENTATIONS = [undefined, 'tab', '4'] as const;

export function checkstyleShare(
  config: string,
  bundled: string,
  guards: readonly string[],
): CheckstyleShare | undefined {
  const nitpicker = nitpickerCheckstyleConfig(bundled);
  function written(text: string, formatting: Formatting): string {
    return withGuardChecks(reportingCheckstyleConfig(text, formatting), guards);
  }
  function unformatted(indentation: string | undefined): string {
    return written(unformattedCheckstyle(nitpicker, indentation), 'unformatted');
  }
  const formatted = written(nitpicker, 'formatted');
  if (
    config !== formatted &&
    config !== written(nitpicker, 'spring') &&
    !UNFORMATTED_INDENTATIONS.some((indentation) => config === unformatted(indentation))
  ) {
    return undefined;
  }
  const answered = new Set(checkModules(formatted));
  const checkstyle = withCheckModules(config, (module) => !answered.has(module));
  return {
    engine: withCheckModules(config, (module) => answered.has(module)),
    checkstyle: checkModules(checkstyle).length > 0 ? checkstyle : undefined,
  };
}

function moduleOf(source: string): string {
  const name = textOf(source.slice(source.lastIndexOf('.') + 1).split('#')[0]);
  return name.endsWith('Check') ? name.slice(0, -'Check'.length) : name;
}

function configModules(config: string): Set<string> {
  return new Set([...config.matchAll(CONFIG_MODULE)].map(([, name]) => textOf(name)));
}

function rowOf(finding: unknown): CheckstyleRow & { readonly rule: string } {
  const rule = textOf(fieldOf(finding, 'rule'));
  return {
    file: textOf(fieldOf(finding, 'file')),
    rule,
    source: rule,
    line: Number(fieldOf(finding, 'line')),
    column: Number(fieldOf(finding, 'column') ?? 0),
    message: textOf(fieldOf(finding, 'message')),
  };
}

function byPosition(left: CheckstyleRow, right: CheckstyleRow): number {
  return left.line - right.line || left.column - right.column;
}

type EngineCall = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
};

const BYTE_ORDER_MARK = [0xef, 0xbb, 0xbf];
const LINE_BREAK = /\r\n|\r|\n/u;

function hasByteOrderMark(file: string): boolean {
  const bytes = readFileSync(file);
  return BYTE_ORDER_MARK.every((byte, index) => bytes[index] === byte);
}

function isFileNameFilteredByCheckstyle(file: string): boolean {
  return file.endsWith('module-info.java');
}

function* engineReport(list: string, out: string, call: EngineCall): EngineSteps<unknown> {
  const { status, stderr } = yield {
    argumentList: ['--rules', 'Checkstyle', '--files', list, '--out', out],
    binary: call.binary,
    environment: call.environment,
  };
  if (status !== 0 || !existsSync(out)) {
    throw new Error(stderr.trim() || `exit status ${String(status)}`);
  }
  const report = javaReport(parseJson(readFileSync(out, 'utf8')));
  rmSync(out, { force: true });
  rmSync(list, { force: true });
  return report;
}

function engineUnparsed(
  report: unknown,
  rows: readonly CheckstyleRow[],
  sent: ReadonlySet<string>,
): string[] {
  const named = [
    ...textsOf(fieldOf(report, 'syntaxErrorFiles')),
    ...rows.filter(({ source }) => source === UNPARSED).map(({ file }) => file),
  ];
  for (const file of named) {
    if (!sent.has(file)) {
      throw new Error(`the engine named a file it was not given: ${file}`);
    }
  }
  return named;
}

function writeEngineReport(
  plan: CheckstyleEnginePlan,
  config: string,
  {
    handled,
    rows,
  }: { readonly handled: readonly string[]; readonly rows: readonly CheckstyleRow[] },
): void {
  const modules = configModules(config);
  const handledFiles = new Set(handled);
  const kept = rows
    .filter(({ file, source }) => handledFiles.has(file) && modules.has(moduleOf(source)))
    .toSorted(byPosition);
  writeFileSync(plan.engineReport, checkstyleXml(plan.version, fileElements(handled, kept)));
}

type EngineRun = { readonly files: readonly string[]; readonly unparsed: readonly string[] };

function* engineFindings(
  plan: CheckstyleEnginePlan,
  config: string,
  call: EngineCall,
): EngineSteps<EngineRun> {
  const files = readFileSync(plan.files, 'utf8')
    .split(LINE_BREAK)
    .filter((file) => file !== '' && !isFileNameFilteredByCheckstyle(file));
  const unparsed = new Set<string>();
  const sent = files.filter((file) => !hasByteOrderMark(file));
  const list = `${plan.engineReport}.files.txt`;
  writeFileSync(list, sent.join('\n'));
  const report = yield* engineReport(list, `${plan.engineReport}.json`, call);
  const rows = listOf(fieldOf(report, 'findings')).map(rowOf);
  for (const file of engineUnparsed(report, rows, new Set(sent))) {
    unparsed.add(file);
  }
  if (Number(fieldOf(report, 'files')) !== sent.length) {
    throw new Error('the engine did not read every file');
  }
  writeEngineReport(plan, config, { handled: files.filter((file) => !unparsed.has(file)), rows });
  return { files, unparsed: files.filter((file) => unparsed.has(file)) };
}

function leftToCheckstyle(
  plan: CheckstyleEnginePlan,
  { checkstyle }: CheckstyleShare,
  { files, unparsed }: EngineRun,
): readonly string[] {
  if (checkstyle === undefined) {
    return unparsed;
  }
  if (unparsed.length > 0) {
    throw new Error(`the engine could not parse ${unparsed.join(', ')}`);
  }
  writeFileSync(plan.leftConfig, checkstyle);
  return files;
}

function readable(file: string): string | undefined {
  return isFile(file) ? readFileSync(file, 'utf8') : undefined;
}

function removeOutputs(plan: CheckstyleEnginePlan): void {
  rmSync(plan.engineReport, { force: true });
  rmSync(plan.left, { force: true });
  rmSync(plan.leftConfig, { force: true });
}

function* runOnShare(
  plan: CheckstyleEnginePlan,
  { config, bundled, call }: { config: string; bundled: string; call: EngineCall },
): EngineSteps<string[] | undefined> {
  const share = checkstyleShare(config, bundled, plan.guards);
  if (share === undefined) {
    return undefined;
  }
  const left = leftToCheckstyle(plan, share, yield* engineFindings(plan, share.engine, call));
  writeFileSync(plan.left, left.join('\n'));
  return [...left];
}

/**
 * The engine's part of a Checkstyle report as steps (see `runSteps`): ends with the files left to Checkstyle
 * (none when the engine answered every check), or undefined when Checkstyle runs on every file.
 */
export function* checkstyleSteps(
  plan: CheckstyleEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<string[] | undefined> {
  removeOutputs(plan);
  const binary = findEngine(environment);
  const config = readable(plan.config);
  const bundled = readable(plan.bundled);
  if (binary === undefined || config === undefined || bundled === undefined) {
    return undefined;
  }
  try {
    return yield* runOnShare(plan, { config, bundled, call: { binary, environment } });
  } catch (error) {
    removeOutputs(plan);
    log?.write(
      `nitpicker: the engine did not run the Checkstyle checks, Checkstyle does: ${messageOf(error)}\n`,
    );
    return undefined;
  }
}

export function checkstyleOnEngine(
  plan: CheckstyleEnginePlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): string[] | undefined {
  return runSteps(checkstyleSteps(plan, environment, log), run);
}
