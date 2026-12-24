import { writeFileSync } from 'node:fs';
import type { EngineHooks } from '../../../engine/engine-run.mts';
import type { ProjectCheckRequest } from '../engine-rule-findings.mts';

export function requestFor(files: readonly string[]): ProjectCheckRequest {
  return {
    projectRoot: '/project',
    files,
    environment: { NITPICKER_ENGINE: process.execPath },
    analyzerName: 'structure',
    exceptions: undefined,
  };
}

export function answering(output: unknown): EngineHooks {
  return {
    run: (argumentList) => {
      const out = argumentList[argumentList.indexOf('--out') + 1] ?? '';
      writeFileSync(out, JSON.stringify(output));
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}
