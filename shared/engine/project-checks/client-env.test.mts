import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { EngineHooks } from '../engine-run.mts';
import { clientEnvFindings } from './client-env.mts';

const REQUEST = {
  projectRoot: '/project',
  files: ['src/env.ts'],
  environment: { NITPICKER_ENGINE: process.execPath },
  analyzerName: 'structure',
  exceptions: undefined,
};

function answering(output: unknown): EngineHooks {
  return {
    run: (argumentList) => {
      const out = argumentList[argumentList.indexOf('--out') + 1] ?? '';
      writeFileSync(out, JSON.stringify(output));
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}

const ROW = { rule: 'undefined-client-env', file: 'src/env.ts', line: 2, message: 'undefined' };

describe('clientEnvFindings', () => {
  it('reports each read the engine names', () => {
    const found = clientEnvFindings(REQUEST, answering({ findings: [ROW] }));
    expect(found).toMatchObject([
      {
        tool: 'structure',
        rule: 'undefined-client-env',
        path: 'src/env.ts',
        location: { line: 2 },
      },
    ]);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [
      { paths: ['src/env.ts'], rule: 'undefined-client-env', reason: 'injected' },
    ];
    const found = clientEnvFindings({ ...REQUEST, exceptions }, answering({ findings: [ROW] }));
    expect(found).toEqual([]);
  });

  it('reports nothing when the engine fails', () => {
    const failed = { run: () => ({ status: 1, stdout: '', stderr: 'boom' }) };
    expect(clientEnvFindings(REQUEST, failed)).toEqual([]);
  });
});
