import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { explainedError } from '../../../../shared/messages/troubleshooting.mts';
import { fieldOf, messageOf } from '../../../../shared/values/readers.mts';
import type { EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';

type SkipRequest = {
  readonly reportDir: string;
  readonly file: string;
  readonly placeholders?: Readonly<Record<string, string>>;
};

export function noFittingJdk(problem: string): Error {
  return Object.defineProperty(explainedError(problem), 'noFittingJdk', { value: true });
}

export function isNoFittingJdk(error: unknown): boolean {
  return fieldOf(error, 'noFittingJdk') === true;
}

function writeReport(reportDir: string, name: string, content: string): void {
  const full = path.resolve(reportDir, name);
  if (!full.startsWith(path.resolve(reportDir) + path.sep)) {
    throw new Error(`${name} is outside the report directory ${reportDir}`);
  }
  writeFileSync(full, content);
}

function skipped({ reportDir, file, placeholders = {} }: SkipRequest, error: unknown): void {
  if (!isNoFittingJdk(error)) {
    throw error;
  }
  writeReport(reportDir, file, `${messageOf(error)}\n`);
  for (const [name, content] of Object.entries(placeholders)) {
    writeReport(reportDir, name, content);
  }
}

export function* skipStepsWithoutJdk(
  request: SkipRequest,
  steps: EngineSteps<void>,
): EngineSteps<void> {
  try {
    yield* steps;
  } catch (error) {
    skipped(request, error);
  }
}

export function skipWithoutJdk(request: SkipRequest, action: () => void): void {
  try {
    action();
  } catch (error) {
    skipped(request, error);
  }
}
