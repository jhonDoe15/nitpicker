import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Finding, RunNote } from '../../values/findings.mts';
import { fieldOf, messageOf, optionalText, parseJson, textOf } from '../../values/readers.mts';

export type EngineNotice = {
  readonly step: string;
  readonly tool: string;
  readonly label: string;
  readonly unchecked: string;
  readonly reason: string;
  readonly failed: boolean;
  readonly ranInstead?: true;
  readonly advice?: string;
};

export const ENGINE_UNAVAILABLE_RULE = 'engine-unavailable';
export const ENGINE_ABSENT = 'is off (NITPICKER_ENGINE=off) or has no binary for this platform';
export const NO_ENGINE_REASON = `the engine ${ENGINE_ABSENT}`;
const DID_NOT_RUN = ' did not run: ';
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

export type NoticeStep = Pick<EngineNotice, 'step' | 'tool' | 'label' | 'unchecked' | 'advice'>;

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
  return read.kind === 'unreadable' ? undefined : storedNoticeOf(read.value);
}

function adviceOf(value: unknown): Pick<EngineNotice, 'advice'> {
  return typeof value === 'string' ? { advice: value } : {};
}

export function storedNoticeOf(value: unknown): EngineNotice | undefined {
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
        ...(fieldOf(value, 'ranInstead') === true ? { ranInstead: true } : {}),
        ...adviceOf(fieldOf(value, 'advice')),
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

function keyOf({ step, reason, ranInstead }: EngineNotice): string {
  return ranInstead === true ? JSON.stringify([step, reason]) : step;
}

export function engineNoticesUnder(roots: readonly string[]): EngineNotice[] {
  const files = [...new Set(roots.map((root) => path.resolve(root)))].flatMap(noticeFilesUnder);
  const byStep = new Map<string, EngineNotice>();
  for (const file of [...new Set(files)].toSorted()) {
    const notice = noticeOf(file);
    const known = notice === undefined ? undefined : byStep.get(keyOf(notice));
    if (notice !== undefined && (known === undefined || (notice.failed && !known.failed))) {
      byStep.set(keyOf(notice), notice);
    }
  }
  return [...byStep.values()].toSorted((left, right) => left.step.localeCompare(right.step));
}

export function engineNoticeMessage(notice: EngineNotice): string {
  const { unchecked, reason, label } = notice;
  const why = reason.replace(/\.$/u, '');
  if (notice.ranInstead === true) {
    return `${unchecked} ran in ${label} instead: ${why}.`;
  }
  const instead = `nitpicker does not start ${label} in their place`;
  const advice = notice.advice ?? `${instead}; install or fix the engine to check them.`;
  return `${unchecked}${DID_NOT_RUN}${why}. ${advice}`;
}

/** What a message says did not run because no engine could be started; nothing for any other message. */
export function uncheckedWithoutEngine(message: string): string | undefined {
  const [unchecked, why] = message.split(DID_NOT_RUN);
  return why?.includes(ENGINE_ABSENT) === true ? unchecked : undefined;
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
