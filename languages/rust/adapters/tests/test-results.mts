import {
  childrenNamed,
  parseXml,
  testCaseProblem,
  type XmlElement,
} from '../../../../shared/ingest/report-records.mts';

export type TestOutcome = 'passed' | 'failed' | 'ignored';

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
const OUTCOMES: Readonly<Record<string, TestOutcome>> = {
  ok: 'passed',
  FAILED: 'failed',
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
    return [
      { name, outcome, ...(outcome === 'failed' ? { output: outputs.get(name) ?? '' } : {}) },
    ];
  });
}

function caseResult(testCase: XmlElement): TestResult {
  const problem = testCaseProblem(testCase)?.problem;
  const skipped = childrenNamed(testCase, 'skipped').length > 0;
  const seconds = Number(testCase.attrs['time']);
  const binary = testCase.attrs['classname'];
  return {
    name: testCase.attrs['name'] ?? '',
    ...(binary === undefined ? {} : { binary }),
    outcome: problem === undefined ? (skipped ? 'ignored' : 'passed') : 'failed',
    ...(Number.isFinite(seconds) ? { seconds } : {}),
    ...(problem === undefined ? {} : { output: problem.text ?? problem.attrs['message'] ?? '' }),
  };
}

/** The tests of a cargo-nextest JUnit report, with each test's time and each failure's output. */
export function parseNextestJunit(text: string): TestResult[] {
  return childrenNamed(parseXml(text), 'testsuite')
    .flatMap((suite) => childrenNamed(suite, 'testcase'))
    .map(caseResult);
}
