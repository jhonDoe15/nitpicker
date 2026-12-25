import {
  INTERNAL_ERROR_RULE,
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
  return {
    tool: 'kotlin',
    rule: INTERNAL_ERROR_RULE,
    path: '.',
    identity: `${INTERNAL_ERROR_RULE}:${checks}`,
    message: withInternalFrames(
      textOf(
        withTroubleshooting(
          `Internal error in the kotlin analyzer, so its ${checks} checks did not run: ${messageOf(error)}`,
          TROUBLESHOOTING_ANCHORS.analyzerCrashed,
        ),
      ),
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
