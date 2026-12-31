import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { withEngineNoticesSync } from '../../engine/notices/notice-scope.mts';
import { engineHygieneFindings } from './engine-rows.mts';

const tempProject = useTempProjects('nitpicker-fake-engine-');

function engineThat(script: string): string {
  const binary = path.join(tempProject({}), 'engine');
  writeFileSync(binary, `#!/bin/sh\n${script}\n`, { mode: 0o755 });
  return binary;
}

describe('engineHygieneFindings', () => {
  it('names the engine command that failed and what it said', () => {
    const binary = engineThat('echo "  broken index  " >&2; exit 1');

    expect(() =>
      engineHygieneFindings({
        tool: 'hygiene',
        binary,
        unchecked: 'The search',
        rules: new Set(),
        commandArguments: () => ['migration-check'],
      }),
    ).toThrow(new Error('nitpicker-engine migration-check failed: broken index'));
  });

  it('says what was not checked when there is no engine', () => {
    const { value, runNotes } = withEngineNoticesSync(() =>
      engineHygieneFindings({
        tool: 'repository-hygiene',
        binary: undefined,
        rules: new Set(['migration-changed']),
        unchecked: 'The comparison of the migrations',
        commandArguments: () => ['migrations'],
      }),
    );

    expect(value).toEqual([]);
    expect(
      runNotes.map(({ message }) =>
        message.includes('The comparison of the migrations did not run'),
      ),
    ).toEqual([true]);
  });
});
