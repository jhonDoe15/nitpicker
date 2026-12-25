import {
  isProgramError,
  withInternalFrames,
} from '../../../../../../shared/messages/crashes/internal-error.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../../../../shared/messages/troubleshooting.mts';
import type { Finding } from '../../../../../../shared/values/findings.mts';
import { messageOf, textOf } from '../../../../../../shared/values/readers.mts';

function crashFinding(checks: string, error: unknown): Finding {
  const summary = `Internal error in the kotlin analyzer, so its ${checks} checks did not run: ${messageOf(error)}`;
  return {
    tool: 'kotlin',
    rule: 'internal-error',
    path: '.',
    identity: `internal-error:${checks}`,
    message: withInternalFrames(
      textOf(withTroubleshooting(summary, TROUBLESHOOTING_ANCHORS.analyzerCrashed)),
      error,
    ),
    classification: 'tool-error',
  };
}

export function crashContained<T>(checks: string, run: () => readonly T[]): (T | Finding)[] {
  try {
    return [...run()];
  } catch (error) {
    if (!isProgramError(error)) {
      throw error;
    }
    return [crashFinding(checks, error)];
  }
}
