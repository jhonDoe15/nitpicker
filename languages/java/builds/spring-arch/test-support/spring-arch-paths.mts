import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type { TestContext } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { SPRING_ARCH_ENGINE_LOG } from '../spring-arch-engine.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export function springArchEngineMissing(environment: Environment): boolean {
  return findEngine(environment) === undefined;
}

export function skipWithoutSpringArchEngine(context: TestContext, environment: Environment): void {
  if (!springArchEngineMissing(environment)) {
    return;
  }
  if (environment['CI'] === 'true' && environment['NITPICKER_JAVA_E2E'] === '1') {
    throw new Error(
      'The CI Java end-to-end run must have the engine binary: the Spring architecture rules run only on it.',
    );
  }
  context.skip(true, 'the Spring architecture rules run only on the engine binary');
}

export function springArchRanOnEngine(reportDirectory: string): boolean {
  const log = path.join(reportDirectory, SPRING_ARCH_ENGINE_LOG);
  return existsSync(log) && readFileSync(log, 'utf8').startsWith('the engine ran');
}
