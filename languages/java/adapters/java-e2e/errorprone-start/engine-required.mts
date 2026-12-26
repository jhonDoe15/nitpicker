import type { TestContext } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export function skipWithoutEngine(context: TestContext, environment: Environment): void {
  if (findEngine(environment) !== undefined) {
    return;
  }
  if (environment['CI'] === 'true') {
    throw new Error(
      'The CI Java end-to-end run must have the engine binary: the start guards cannot check Error Prone without it.',
    );
  }
  context.skip(
    true,
    'the engine binary is what keeps Error Prone from starting, so there is nothing to check without it',
  );
}
