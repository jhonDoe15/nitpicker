import { format as formatOutput } from 'node:util';

export type Signal = {
  readonly file: string;
  readonly rule: string;
  readonly source: string;
  readonly message?: string;
  readonly unparsed?: true;
};

export type Allowance = Signal & { readonly count: number };

type Notice = { readonly message: string };

type Collected = {
  readonly value: readonly Signal[];
  readonly runNotes: readonly Notice[];
  readonly failures: readonly Notice[];
};

type Writers = {
  readonly out: (text: string) => void;
  readonly err: (text: string) => void;
};

export type Verdict = {
  readonly collected: Collected;
  readonly architecture: () => readonly Signal[];
  readonly regressionsOf: (signals: readonly Signal[]) => readonly Allowance[];
};

function regressionLine(item: Allowance): string {
  return formatOutput(item.file, item.rule, item.source, 'count:', item.count);
}

function reportedRegressions(regressions: readonly Allowance[], write: Writers): number {
  for (const item of regressions) {
    write.err(regressionLine(item) + '\n');
  }
  write.err(
    formatOutput(
      'Coding standards failed. Fix the new sites; do not expand the legacy allowance.',
    ) + '\n',
  );
  return 1;
}

export function standardsExit(
  { collected, architecture, regressionsOf }: Verdict,
  write: Writers,
): number {
  for (const { message } of [...collected.runNotes, ...collected.failures]) {
    write.err(`${message}\n`);
  }
  if (collected.failures.length > 0) {
    return 2;
  }
  const signals = [...collected.value, ...architecture()].filter(
    (signal) => signal.unparsed !== true,
  );
  const regressions = regressionsOf(signals);
  if (regressions.length > 0) {
    return reportedRegressions(regressions, write);
  }
  write.out(formatOutput('Coding standards passed.') + '\n');
  return 0;
}
