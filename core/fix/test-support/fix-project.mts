import { readFileSync } from 'node:fs';
import { runCli as nitpickerCli } from '../../cli.mts';
import { fakeAnalyzer, useCliFixtures } from '../../command/test-support/cli-harness.mts';
import { policy } from '../../diff/execution/test-support/analyzer-findings.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { fixtureGit } from '../../diff/git/test-support/git-repository.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { containedPath } from '../tool-steps/paths/contained-path.mts';
import type { ExitCode } from '../../cli-context.mts';
import type { Finding } from '../../../shared/values/findings.mts';

export type FixRun = {
  readonly committed: Readonly<Record<string, string>>;
  readonly changed: Readonly<Record<string, string>>;
  readonly cliArguments?: readonly string[];
  readonly prepare?: ((root: string) => void) | undefined;
  readonly realAnalyzers?: true | undefined;
  readonly environment?: NodeJS.ProcessEnv | undefined;
};

export type FixResult = {
  readonly exitCode: ExitCode;
  readonly stdout: string;
  readonly stderr: string;
  readonly read: (name: string) => string;
  readonly baseSource: (name: string) => string;
  readonly newFindings: () => readonly Finding[];
  readonly toolErrors: () => readonly Finding[];
};

const parseFindings: (text: string) => readonly Finding[] = JSON.parse;

function readReport(outputRoot: string, name: string): readonly Finding[] {
  return parseFindings(readFileSync(containedPath(outputRoot, name), 'utf8'));
}

export function useFixProject(): { readonly fix: (run: FixRun) => Promise<FixResult> } {
  const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);

  async function fix({
    committed,
    changed,
    cliArguments = ['--fix', '--no-cache'],
    prepare,
    realAnalyzers,
    environment,
  }: FixRun): Promise<FixResult> {
    const repository = createRepository({ 'quality-policy.json': policy(), ...committed });
    prepare?.(repository.root);
    writeFiles(repository.root, changed);
    const output = captureOutput();
    const outputRoot = makeOutputRoot();
    const exitCode = await runCli({
      arguments_: [...cliArguments, '--base', repository.baseRef, '--output', outputRoot],
      currentProjectRoot: repository.root,
      ...(realAnalyzers === true ? {} : { analyzers: [fakeAnalyzer()] }),
      ...(environment === undefined ? {} : { environment }),
      stdout: output.stdout,
      stderr: output.stderr,
    });
    return {
      exitCode,
      stdout: output.stdoutText,
      stderr: output.stderrText,
      read: (name: string) => readFileSync(containedPath(repository.root, name), 'utf8'),
      baseSource: (name: string) =>
        fixtureGit(repository.root, ['show', `${repository.baseRef}:${name}`]),
      newFindings: () => readReport(outputRoot, 'new-findings.json'),
      toolErrors: () => readReport(outputRoot, 'tool-errors.json'),
    };
  }

  return { fix };
}

export function fixReport(stdout: string): string {
  const start = stdout.indexOf('Fixed files:');
  return stdout.slice(start, stdout.indexOf('Base: ', start));
}
