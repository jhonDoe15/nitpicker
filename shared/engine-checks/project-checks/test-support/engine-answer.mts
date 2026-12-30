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

function valueOf(argumentList: readonly string[], flag: string): string | undefined {
  const at = argumentList.indexOf(flag);
  return at === -1 ? undefined : argumentList[at + 1];
}

export function rulesAsked(argumentList: readonly string[]): string[] {
  return valueOf(argumentList, '--rules')?.split(',') ?? [];
}

export function answering(output: object): EngineHooks {
  return {
    run: (argumentList) => {
      const checks = Object.fromEntries(rulesAsked(argumentList).map((rule) => [rule, output]));
      writeFileSync(valueOf(argumentList, '--out') ?? '', JSON.stringify({ ...output, checks }));
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}
