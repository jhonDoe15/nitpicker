import {
  childrenNamed,
  parseXml,
  testCaseProblem,
  type XmlElement,
} from '../../../../shared/ingest/report-records.mts';

type TestOutcome = 'passed' | 'failed' | 'ignored';

export type TestResult = {
  readonly name: string;
  readonly outcome: TestOutcome;
  readonly seconds?: number | undefined;
  readonly output?: string | undefined;
  readonly binary?: string | undefined;
};

const RESULT_LINE = /^test (?<name>\S+)(?: - should panic)? \.\.\. (?<status>ok|FAILED|ignored)\b/u;
const OUTPUT_HEADER = /^---- (?<name>\S+) std(?:out|err) ----$/u;
const SECTION_END = /^(?:failures:|successes:|test result:)/u;
const FAILED: TestOutcome = 'failed';
const OUTCOMES: Readonly<Record<string, TestOutcome>> = {
  ok: 'passed',
  FAILED,
  ignored: 'ignored',
};

function captured(lines: readonly string[]): Map<string, string> {
  const outputs = new Map<string, string[]>();
  let current: string[] | undefined;
  for (const line of lines) {
    const name = OUTPUT_HEADER.exec(line)?.groups?.['name'];
    if (name !== undefined) {
      current = outputs.get(name) ?? [];
      outputs.set(name, current);
    } else if (SECTION_END.test(line)) {
      current = undefined;
    } else {
      current?.push(line);
    }
  }
  return new Map([...outputs].map(([name, text]) => [name, text.join('\n').trim()]));
}

/** The tests of `cargo test` output (libtest's human format), with each failure's captured output. */
export function parseLibtestOutput(stdout: string): TestResult[] {
  const lines = stdout.split(/\r?\n/u);
  const outputs = captured(lines);
  return lines.flatMap((line) => {
    const groups = RESULT_LINE.exec(line)?.groups;
    const outcome = OUTCOMES[groups?.['status'] ?? ''];
    const name = groups?.['name'];
    if (name === undefined || outcome === undefined) {
      return [];
    }
    return [{ name, outcome, ...(outcome === FAILED ? { output: outputs.get(name) ?? '' } : {}) }];
  });
}

function caseOutcome(testCase: XmlElement, failed: boolean): TestOutcome {
  if (failed) {
    return FAILED;
  }
  return childrenNamed(testCase, 'skipped').length > 0 ? 'ignored' : 'passed';
}

function secondsOf(time: string | undefined): number {
  return time === undefined || time.trim() === '' ? Number.NaN : Number(time);
}

function problemOutput(problem: XmlElement | undefined): { output?: string } {
  return problem === undefined ? {} : { output: problem.text ?? problem.attrs['message'] ?? '' };
}

function caseResult(testCase: XmlElement): TestResult {
  const problem = testCaseProblem(testCase)?.problem;
  const seconds = secondsOf(testCase.attrs['time']);
  const binary = testCase.attrs['classname'];
  return {
    name: testCase.attrs['name'] ?? '',
    ...(binary === undefined ? {} : { binary }),
    outcome: caseOutcome(testCase, problem !== undefined),
    ...(Number.isFinite(seconds) ? { seconds } : {}),
    ...problemOutput(problem),
  };
}

/** The tests of a cargo-nextest JUnit report, with each test's time and each failure's output. */
export function parseNextestJunit(text: string): TestResult[] {
  return childrenNamed(parseXml(text), 'testsuite')
    .flatMap((suite) => childrenNamed(suite, 'testcase'))
    .map(caseResult);
}
