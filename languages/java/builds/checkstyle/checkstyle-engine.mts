import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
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
import { checkstyleShare, type CheckstyleShare } from './checkstyle-share.mts';
import { configKeys, sourceKey } from './project/config-modules.mts';
import { projectLayer } from './project/project-share.mts';
import { checkstyleXml, fileElements, type CheckstyleRow } from './checkstyle-xml.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';
import {
  clearEngineNotice,
  engineReasonOf,
  NO_ENGINE_REASON,
  noticeFor,
  writeEngineNotice,
} from '../../../../shared/engine/notices/engine-notices.mts';

export { checkstyleShare } from './checkstyle-share.mts';

export type CheckstyleEnginePlan = {
  readonly config: string;
  readonly bundled: string;
  readonly guards: readonly string[];
  readonly files: string;
  readonly engineReport: string;
  readonly left: string;
  readonly leftConfig: string;
  readonly version: string;
  readonly suppressions?: string;
  readonly configFolder?: string;
};

const UNPARSED = 'CheckstyleUnparsed';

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
    suppressions: planText(plan, 'suppressions'),
    configFolder: planText(plan, 'configFolder'),
  };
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
  readonly report: string;
  readonly binary: string;
  readonly environment: EngineEnvironment;
};

const BYTE_ORDER_MARK = [0xef, 0xbb, 0xbf];
const LINE_BREAK = /\r\n|\r|\n/u;

type MarkedFile = { readonly file: string; readonly hasTabs: boolean };

function markedFiles(files: readonly string[]): MarkedFile[] {
  return files.flatMap((file) => {
    const bytes = readFileSync(file);
    const isMarked = BYTE_ORDER_MARK.every((byte, index) => bytes[index] === byte);
    return isMarked ? [{ file, hasTabs: bytes.includes('\t') }] : [];
  });
}

function isFileNameFilteredByCheckstyle(file: string): boolean {
  return file.endsWith('module-info.java');
}

function* engineReport(rules: string, list: string, call: EngineCall): EngineSteps<unknown> {
  const out = `${call.report}.json`;
  const { status, stderr } = yield {
    argumentList: ['--rules', rules, '--files', list, '--out', out],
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
  { engine, isSuppressed }: CheckstyleShare,
  {
    handled,
    rows,
  }: { readonly handled: readonly string[]; readonly rows: readonly CheckstyleRow[] },
): void {
  const modules = configKeys(engine);
  const handledFiles = new Set(handled);
  const kept = rows
    .filter(
      (row) =>
        handledFiles.has(row.file) &&
        modules.has(sourceKey(row.source)) &&
        isSuppressed?.(row) !== true,
    )
    .toSorted(byPosition);
  writeFileSync(plan.engineReport, checkstyleXml(plan.version, fileElements(handled, kept)));
}

type EngineRun = { readonly files: readonly string[]; readonly unparsed: readonly string[] };

function listedFiles(plan: CheckstyleEnginePlan): string[] {
  return readFileSync(plan.files, 'utf8')
    .split(LINE_BREAK)
    .filter((file) => file !== '' && !isFileNameFilteredByCheckstyle(file));
}

function* engineFindings(
  plan: CheckstyleEnginePlan,
  share: CheckstyleShare,
  call: EngineCall,
): EngineSteps<EngineRun> {
  const files = listedFiles(plan);
  const marked = markedFiles(files);
  const isCheckingTabs = configKeys(share.engine).has('FileTabCharacter');
  const unparsed = new Set(
    marked.filter(({ hasTabs }) => hasTabs && isCheckingTabs).map(({ file }) => file),
  );
  const sent = files.filter((file) => marked.every((unread) => unread.file !== file));
  const list = `${plan.engineReport}.files.txt`;
  writeFileSync(list, sent.join('\n'));
  const report = yield* engineReport(share.rules, list, call);
  const rows = listOf(fieldOf(report, 'findings')).map(rowOf);
  for (const file of engineUnparsed(report, rows, new Set(sent))) {
    unparsed.add(file);
  }
  if (Number(fieldOf(report, 'files')) !== sent.length) {
    throw new Error('the engine did not read every file');
  }
  writeEngineReport(plan, share, { handled: files.filter((file) => !unparsed.has(file)), rows });
  return { files, unparsed: files.filter((file) => unparsed.has(file)) };
}

function leftToCheckstyle(
  plan: CheckstyleEnginePlan,
  { checkstyle }: CheckstyleShare,
  { files, unparsed }: EngineRun,
): readonly string[] | undefined {
  if (checkstyle === undefined) {
    return unparsed;
  }
  if (unparsed.length > 0) {
    return undefined;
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

const NOT_RUN = 'nitpicker: the engine did not run the Checkstyle checks, and Checkstyle';
const CHECKSTYLE_STEP = {
  step: 'checkstyle',
  tool: 'checkstyle',
  label: 'Checkstyle',
  unchecked: "nitpicker's Checkstyle checks that run on the engine",
};

function notChecked(
  plan: CheckstyleEnginePlan,
  { isSuppressed }: CheckstyleShare,
  { reason, failed }: { readonly reason: string; readonly failed: boolean },
): string[] | undefined {
  removeOutputs(plan);
  if (isSuppressed !== undefined) {
    return undefined;
  }
  writeFileSync(plan.engineReport, checkstyleXml(plan.version, fileElements([], [])));
  writeFileSync(plan.left, '');
  writeEngineNotice(path.dirname(plan.engineReport), noticeFor(CHECKSTYLE_STEP, reason, failed));
  return [];
}

function* runOnShare(
  plan: CheckstyleEnginePlan,
  share: CheckstyleShare,
  call: EngineCall,
): EngineSteps<string[] | undefined> {
  const left = leftToCheckstyle(plan, share, yield* engineFindings(plan, share, call));
  if (left === undefined) {
    removeOutputs(plan);
    return undefined;
  }
  writeFileSync(plan.left, left.join('\n'));
  return [...left];
}

/**
 * The engine's part of a Checkstyle report as steps (see `runSteps`): ends with the files left to Checkstyle
 * (none when the engine answered every check), or undefined when Checkstyle runs on every file: a project
 * configuration the engine cannot answer or apply the filters of, or files the engine could not parse next to checks
 * it does not have. With the engine off or failing, nitpicker's checks are not run, with a notice; with a project
 * configuration Checkstyle runs every check.
 */
export function* checkstyleSteps(
  plan: CheckstyleEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<string[] | undefined> {
  removeOutputs(plan);
  clearEngineNotice(path.dirname(plan.engineReport), CHECKSTYLE_STEP.step);
  const config = readable(plan.config);
  const bundled = readable(plan.bundled);
  const share =
    config === undefined || bundled === undefined
      ? undefined
      : checkstyleShare({ config, bundled, guards: plan.guards, project: projectLayer(plan) });
  if (share === undefined) {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    return notChecked(plan, share, { reason: NO_ENGINE_REASON, failed: false });
  }
  try {
    return yield* runOnShare(plan, share, { report: plan.engineReport, binary, environment });
  } catch (error) {
    const instead = share.isSuppressed === undefined ? 'does not run them' : 'runs them all';
    log?.write(`${NOT_RUN} ${instead}: ${messageOf(error)}\n`);
    return notChecked(plan, share, { reason: engineReasonOf(error), failed: true });
  }
}

export function checkstyleOnEngine(
  plan: CheckstyleEnginePlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): string[] | undefined {
  return runSteps(checkstyleSteps(plan, environment, log), run);
}
