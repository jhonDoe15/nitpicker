import { describe, expect, it } from 'vitest';
import { withEngineNoticesSync } from '../../notices/notice-scope.mts';
import { listedQuestion } from './listed-question.mts';

const STEP = { step: 'listed', tool: 'structure', label: 'the check', unchecked: 'The check' };
const FILES = [{ path: '/project/a.rs', display: 'a.rs' }];

function asked(engine: string) {
  return listedQuestion(
    'rust-structure',
    { files: FILES, environment: { NITPICKER_ENGINE: engine }, step: STEP },
    () => 'read',
  );
}

describe('listedQuestion', () => {
  it('reports a tool error for a lost engine and for a command that failed', () => {
    const lost = withEngineNoticesSync(() => asked('/nonexistent/engine').result([]));
    const failed = withEngineNoticesSync(() =>
      asked(process.execPath).result([{ ended: { status: 2, stdout: '', stderr: 'broken' } }]),
    );

    expect(lost.failures).toHaveLength(1);
    expect(failed.failures.map(({ message }) => message)).toEqual([
      expect.stringContaining('rust-structure ended with status 2: broken'),
    ]);
    expect([lost.value, failed.value]).toEqual([undefined, undefined]);
  });
});
