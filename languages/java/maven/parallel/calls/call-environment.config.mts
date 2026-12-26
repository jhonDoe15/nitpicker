import { withoutEngineLog } from '../../../../../shared/engine/notices/crashes/crash-log.mts';

const CALLS_OFF_VARIABLE = 'NITPICKER_NODE_CALLS_OFF';

export function callsAreOff(variables: NodeJS.ProcessEnv = process.env): boolean {
  return variables[CALLS_OFF_VARIABLE] === '1';
}

export function runnerEnvironment(variables: NodeJS.ProcessEnv = process.env): NodeJS.ProcessEnv {
  return withoutEngineLog(variables);
}
