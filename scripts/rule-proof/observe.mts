import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { TOOL_TIMEOUT_MS } from '../../shared/processes/deadlines.mts';
import {
  fieldOf,
  listOf,
  numberOr,
  parseJson,
  textOf,
  textsOf,
} from '../../shared/values/readers.mts';
import { callFor, MAX_OUTPUT, type Call, type Selection, type Target } from './calls.mts';
import type { Checkout } from './sources.mts';

export type Finding = {
  readonly file: string;
  readonly rule: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
};

export type Observation = {
  readonly findings: readonly Finding[];
  readonly unread: readonly string[];
};

const EVERY_RULE = '*';
const PROVEN: Selection = 'proven';
const REPORT_EXIT_STATUSES: readonly number[] = [0, 3];

function sourceOf(found: Checkout, className: string, fileName: string): string {
  const folder = className.split('.').slice(0, -1).join('/');
  const suffix = folder === '' ? fileName : `${folder}/${fileName}`;
  return found.files.find((file) => file === suffix || file.endsWith(`/${suffix}`)) ?? suffix;
}

function inner(dir: string, file: string): string | undefined {
  const found = path.relative(dir, path.resolve(dir, file));
  return found.startsWith('..') || path.isAbsolute(found) ? undefined : found.replaceAll('\\', '/');
}

function reported(found: Checkout, file: string): string {
  if (file === '') {
    return file;
  }
  const own = inner(found.dir, file);
  if (own !== undefined) {
    return own;
  }
  const based =
    found.base === undefined ? undefined : inner(found.base.dir, path.resolve(found.dir, file));
  if (based === undefined) {
    throw new Error(`a finding names a file outside the case: ${file}`);
  }
  return `base/${based}`;
}

function changesNoAnswer(handBack: unknown, problemFiles: readonly string[]): boolean {
  const handed = `/${textOf(fieldOf(handBack, 'file'))}`;
  const elsewhere = !problemFiles.some((file) => handed.endsWith(`/${file}`));
  return (
    (elsewhere || textOf(fieldOf(handBack, 'reason')) === 'no-types') &&
    !textsOf(fieldOf(handBack, 'rules')).includes(EVERY_RULE)
  );
}

function unreadOf(report: unknown, problemFiles: readonly string[] | undefined): string[] {
  return listOf(fieldOf(report, 'handBacks'))
    .filter(
      (handBack) => problemFiles === undefined || !changesNoAnswer(handBack, problemFiles),
    )
    .map(
      (handBack) => `${textOf(fieldOf(handBack, 'file'))} (${textOf(fieldOf(handBack, 'reason'))})`,
    )
    .toSorted();
}

function effectsFindings(found: Checkout, report: unknown): Finding[] {
  return listOf(fieldOf(report, 'violations')).map((row) => ({
    file: sourceOf(found, textOf(fieldOf(row, 'className')), textOf(fieldOf(row, 'fileName'))),
    rule: textOf(fieldOf(row, 'rule')),
    line: numberOr(fieldOf(row, 'line'), 0),
    column: 0,
    message: textOf(fieldOf(row, 'detail') ?? ''),
  }));
}

const PRESET_PREFIX = /^nitpicker\//u;

function ruleId(proven: readonly string[], reported: string): string {
  const short = reported.replace(PRESET_PREFIX, '');
  return proven.includes(short) ? short : reported;
}

function reportFindings(found: Checkout, report: unknown, rules: readonly string[]): Finding[] {
  return listOf(fieldOf(report, 'findings'))
    .map((row) => ({
      file: reported(found, textOf(fieldOf(row, 'file'))),
      rule: ruleId(rules, textOf(fieldOf(row, 'rule'))),
      line: numberOr(fieldOf(row, 'line'), 0),
      column: numberOr(fieldOf(row, 'column'), 0),
      message: textOf(fieldOf(row, 'message')),
    }))
    .filter((finding) => !finding.rule.startsWith('_') || rules.includes(finding.rule));
}

function withCall<Result>(
  target: Target,
  selection: Selection,
  use: (call: Call) => Result,
): Result {
  const scratch = mkdtempSync(`${tmpdir()}${path.sep}rule-proof-`);
  try {
    return use(callFor(target, scratch, selection));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function observe(
  target: Target,
  selection: Selection,
  problemFiles: readonly string[],
): Observation {
  const { engine, proof, found } = target;
  return withCall(target, selection, ({ args, out, binary }) => {
    const run = spawnSync(binary ?? engine.binary, [...args], {
      cwd: found.dir,
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT,
      timeout: TOOL_TIMEOUT_MS,
    });
    if (run.status === null || !REPORT_EXIT_STATUSES.includes(run.status)) {
      throw new Error(`the engine failed (${String(run.status)}): ${run.stderr}`);
    }
    const report = parseJson(readFileSync(out, 'utf8'));
    const read = proof.runner === 'effects' ? effectsFindings : reportFindings;
    const proven = selection === PROVEN;
    const findings = read(found, report, proof.rules).filter(
      (finding) => proof.rules.includes(finding.rule) === proven,
    );
    return { findings, unread: unreadOf(report, proven ? undefined : problemFiles) };
  });
}

export function instructions(target: Target): number {
  const { engine, proof, found } = target;
  if (proof.runner === 'script') {
    throw new Error(`${proof.id}: instructions are counted for the engine only`);
  }
  return withCall(target, PROVEN, ({ args }) => {
    const tool = ['--tool=callgrind', '--callgrind-out-file=/dev/null'];
    const run = spawnSync(engine.valgrind, [...tool, engine.binary, ...args], {
      cwd: found.dir,
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT,
      env: { ...engine.environment, RAYON_NUM_THREADS: '1' },
      timeout: TOOL_TIMEOUT_MS,
    });
    const collected = /Collected : (\d+)/u.exec(run.stderr)?.[1];
    if (collected === undefined) {
      throw new Error(`valgrind gave no instruction count: ${run.stderr}`);
    }
    return Number(collected);
  });
}
