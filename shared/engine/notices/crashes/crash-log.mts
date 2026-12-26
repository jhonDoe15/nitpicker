import { listedUpTo } from '../../../text-order/listed-up-to.mts';
import { mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { addToGroup } from '../../../lists/lists.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../messages/troubleshooting.mts';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import type { Finding } from '../../../values/findings.mts';
import { fieldOf, parseJson, textOf } from '../../../values/readers.mts';

const CRASH_LOG_VARIABLE = 'NITPICKER_ENGINE_CRASHES';
const MAX_NAMED = 3;

type Crash = { readonly pass: string; readonly file: string; readonly reason: string };

export type CrashLog = {
  readonly environment: Readonly<Record<string, string>>;
  readonly findings: (tool: string, root: string) => Finding[];
  readonly remove: () => void;
};

function written(file: string): string {
  return statSync(file, { throwIfNoEntry: false })?.isFile() === true
    ? readFileSync(file, 'utf8')
    : '';
}

export function engineCrashedOn(file: string): boolean {
  const log = process.env[CRASH_LOG_VARIABLE];
  return (
    log !== undefined &&
    loggedLines(written(log)).some((line) => {
      const crashed = textOf(fieldOf(line, 'file')).replaceAll('\\', '/');
      return crashed === file || crashed.endsWith(`/${file}`);
    })
  );
}

function loggedLines(text: string): unknown[] {
  return text
    .split('\n')
    .filter((line) => line !== '')
    .map(parseJson);
}

export function withoutEngineLog(
  environment: Readonly<Record<string, string | undefined>>,
): Record<string, string | undefined> {
  const { [CRASH_LOG_VARIABLE]: _log, ...rest } = environment;
  return rest;
}

function crashOf(value: unknown): Crash {
  return {
    pass: textOf(fieldOf(value, 'pass')),
    file: textOf(fieldOf(value, 'file')),
    reason: textOf(fieldOf(value, 'reason')),
  };
}

function shownFile(file: string, root: string): string {
  const relative = path.isAbsolute(file) ? path.relative(root, file) : file;
  return relative.replaceAll('\\', '/');
}

function crashMessage(file: string, crashes: readonly [Crash, ...Crash[]]): string {
  const passes = [...new Set(crashes.map(({ pass }) => `\`${pass}\``))].join(', ');
  const reasons = [...new Set(crashes.map(({ reason }) => reason))];
  return withTroubleshooting(
    `The engine crashed on \`${file}\` in ${passes} (${listedUpTo(reasons, MAX_NAMED)}), ` +
      'so checks that read this file may be missing from this report. ' +
      'This is a bug in nitpicker, not in your code: please report it.',
    TROUBLESHOOTING_ANCHORS.ruleCrashes,
  );
}

function crashedFileFindings(text: string, tool: string, root: string): Finding[] {
  const byFile = new Map<string, [Crash, ...Crash[]]>();
  for (const crash of loggedLines(text).map(crashOf)) {
    const shown = shownFile(crash.file, root);
    addToGroup(byFile, shown, {
      ...crash,
      reason: crash.reason.replaceAll(crash.file, () => shown),
    });
  }
  return [...byFile].map(([file, crashes]) => ({
    tool,
    rule: 'rule-crashed',
    path: file,
    identity: 'rule-crashed:engine',
    message: crashMessage(file, crashes),
    classification: 'tool-error',
  }));
}

export function openCrashLog(): CrashLog {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-crashes-'));
  const file = path.join(folder, 'crashes.jsonl');
  return {
    environment: { [CRASH_LOG_VARIABLE]: file },
    findings: (tool, root) => crashedFileFindings(written(file), tool, root),
    remove: () => {
      rmSync(folder, { recursive: true, force: true });
    },
  };
}
