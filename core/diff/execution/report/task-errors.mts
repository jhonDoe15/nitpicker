import { ANALYZER_TIMEOUT_KEY } from '../../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { CONFIG_FILE_NAME } from '../../../../shared/config.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../../shared/messages/troubleshooting.mts';
import type { AnalyzerTask } from '../tasks.mts';

type NamedTask = Pick<AnalyzerTask, 'name' | 'timeoutMs'>;

const timeoutKey: string = ANALYZER_TIMEOUT_KEY;
const configFile: string = CONFIG_FILE_NAME;

export function outputLimitError(task: NamedTask): Error {
  return troubleshootingError(
    `${task.name} exceeded the analyzer output limit`,
    TROUBLESHOOTING_ANCHORS.analyzerCrashed,
  );
}

export function timeoutError(task: NamedTask): Error {
  return troubleshootingError(
    `${task.name} timed out after ${String(task.timeoutMs)} ms. To give it more time, set ` +
      `"${timeoutKey}": { "${task.name}": <minutes> } in ${configFile}`,
    TROUBLESHOOTING_ANCHORS.analyzerTimeout,
  );
}

export function stoppedError(task: NamedTask): Error {
  return troubleshootingError(
    `${task.name} was stopped with the analyzer scheduler`,
    TROUBLESHOOTING_ANCHORS.runStopped,
  );
}
