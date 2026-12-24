import {
  type ConsoleEntry,
  REPORT_VARIABLE,
  ROOT_VARIABLE,
  consoleEntry,
  writeReportFile,
} from '../console-report.mts';

type JestReporter = {
  readonly onTestResult: (
    test: unknown,
    testResult: {
      readonly testFilePath: string;
      readonly console?: readonly { readonly type: string; readonly message: string }[] | undefined;
    },
  ) => void;
  readonly onRunComplete: () => void;
};

const KINDS = new Set(['error', 'warn', 'assert']);

const JEST_ASSERTION = /^(\s*)AssertionError(?: \[ERR_ASSERTION\])?: /u;

const NO_ASSERTION_MESSAGE = 'The expression evaluated to a falsy value';

function nodeAssertText(message: string): string {
  const match = JEST_ASSERTION.exec(message);
  if (match === null) {
    return message;
  }
  const text = message.slice(match[0].length);
  const indent = String(match[1]);
  return text === NO_ASSERTION_MESSAGE
    ? `${indent}Assertion failed`
    : `${indent}Assertion failed: ${text}`;
}

export function createJestReporter({
  environment,
  directory,
}: {
  readonly environment: NodeJS.ProcessEnv;
  readonly directory: string;
}): JestReporter {
  const root = environment[ROOT_VARIABLE] ?? directory;
  const entries: ConsoleEntry[] = [];
  return {
    onTestResult(_test, testResult) {
      for (const { type, message } of testResult.console ?? []) {
        const entry = KINDS.has(type)
          ? consoleEntry({
              content: type === 'assert' ? nodeAssertText(message) : message,
              root,
              file: testResult.testFilePath,
              test: '',
            })
          : undefined;
        if (entry !== undefined) {
          entries.push(entry);
        }
      }
    },
    onRunComplete() {
      const reportPath = environment[REPORT_VARIABLE];
      if (reportPath !== undefined && reportPath !== '') {
        writeReportFile(reportPath, entries);
      }
    },
  };
}
