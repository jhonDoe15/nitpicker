import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Finding } from '../../values/findings.mts';
import { fieldOf, messageOf, optionalText, parseJson, textOf } from '../../values/readers.mts';

type EngineNotice = {
  readonly step: string;
  readonly tool: string;
  readonly label: string;
  readonly unchecked: string;
  readonly reason: string;
  readonly failed: boolean;
};
type RunNote = { readonly tool: string; readonly message: string };

const ENGINE_UNAVAILABLE_RULE = 'engine-unavailable';
export const NO_ENGINE_REASON =
  'the engine is off (NITPICKER_ENGINE=off) or has no binary for this platform';
const PREFIX = 'engine-notice-';
const SUFFIX = '.json';

function noticeFile(directory: string, step: string): string {
  return path.join(directory, `${PREFIX}${step}${SUFFIX}`);
}

export function clearEngineNotice(directory: string, step: string): void {
  rmSync(noticeFile(directory, step), { force: true });
}

export function writeEngineNotice(directory: string, notice: EngineNotice): void {
  mkdirSync(directory, { recursive: true });
  writeFileSync(noticeFile(directory, notice.step), `${JSON.stringify(notice)}\n`);
}

export function engineReasonOf(error: unknown): string {
  const text = messageOf(error).trim();
  return `the engine failed: ${text === '' ? 'no message' : text}`;
}

export function noJdkReason(javaHome: string): string {
  return `the engine cannot read the JDK's own classes (no jmods or lib/modules under ${javaHome})`;
}

type NoticeStep = Pick<EngineNotice, 'step' | 'tool' | 'label' | 'unchecked'>;

export function noticeFor(step: NoticeStep, reason: string, failed = false): EngineNotice {
  return { ...step, reason, failed };
}

type NoticeRead =
  { readonly kind: 'read'; readonly value: unknown } | { readonly kind: 'unreadable' };

function readNoticeFile(file: string): NoticeRead {
  try {
    return { kind: 'read', value: parseJson(readFileSync(file, 'utf8')) };
  } catch {
    return { kind: 'unreadable' };
  }
}

function noticeOf(file: string): EngineNotice | undefined {
  const read = readNoticeFile(file);
  if (read.kind === 'unreadable') {
    return undefined;
  }
  const { value } = read;
  const step = optionalText(fieldOf(value, 'step')) ?? '';
  return step === ''
    ? undefined
    : {
        step,
        tool: textOf(fieldOf(value, 'tool')),
        label: textOf(fieldOf(value, 'label')),
        unchecked: textOf(fieldOf(value, 'unchecked')),
        reason: textOf(fieldOf(value, 'reason')),
        failed: fieldOf(value, 'failed') === true,
      };
}

function noticeFilesUnder(root: string): string[] {
  if (!existsSync(root)) {
    return [];
  }
  return readdirSync(root, { recursive: true, encoding: 'utf8' })
    .filter((name) => {
      const base = path.basename(name);
      return base.startsWith(PREFIX) && base.endsWith(SUFFIX);
    })
    .map((name) => path.join(root, name));
}

export function engineNoticesUnder(roots: readonly string[]): EngineNotice[] {
  const files = [...new Set(roots.map((root) => path.resolve(root)))].flatMap(noticeFilesUnder);
  const byStep = new Map<string, EngineNotice>();
  for (const file of [...new Set(files)].toSorted()) {
    const notice = noticeOf(file);
    const known = notice === undefined ? undefined : byStep.get(notice.step);
    if (notice !== undefined && (known === undefined || (notice.failed && !known.failed))) {
      byStep.set(notice.step, notice);
    }
  }
  return [...byStep.values()].toSorted((left, right) => left.step.localeCompare(right.step));
}

function engineNoticeMessage({ unchecked, reason, label }: EngineNotice): string {
  const why = reason.replace(/\.$/u, '');
  const instead = `nitpicker does not start ${label} in their place`;
  return `${unchecked} did not run: ${why}. ${instead}; install or fix the engine to check them.`;
}

export function engineRunNotes(notices: readonly EngineNotice[]): RunNote[] {
  return notices
    .filter(({ failed }) => !failed)
    .map((notice) => ({ tool: notice.tool, message: engineNoticeMessage(notice) }));
}

export function engineFailureFindings(notices: readonly EngineNotice[]): Finding[] {
  return notices
    .filter(({ failed }) => failed)
    .map((notice) => ({
      tool: notice.tool,
      rule: ENGINE_UNAVAILABLE_RULE,
      path: '.',
      identity: `${ENGINE_UNAVAILABLE_RULE}:${notice.step}`,
      message: engineNoticeMessage(notice),
      classification: 'tool-error',
    }));
}
