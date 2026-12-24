import { describe, expect, it } from 'vitest';
import { clientEnvFindings } from './client-env.mts';
import { answering, requestFor } from './test-support/engine-answer.mts';

const REQUEST = requestFor(['src/env.ts']);
const ROW = { rule: 'undefined-client-env', file: 'src/env.ts', line: 2, message: 'undefined' };

describe('clientEnvFindings', () => {
  it('reports each read the engine names', () => {
    const found = clientEnvFindings(REQUEST, answering({ findings: [ROW] }));
    expect(found).toEqual([
      {
        tool: 'structure',
        rule: 'undefined-client-env',
        classification: 'descriptive',
        identity: 'undefined-client-env:eb045d78d273107348b0300c',
        path: 'src/env.ts',
        location: { line: 2 },
        message:
          'undefined If this is intended, add {"rule":"undefined-client-env","paths":["src/env.ts"],' +
          '"reason":"..."} to "exceptions" in nitpicker.config.json.',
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
