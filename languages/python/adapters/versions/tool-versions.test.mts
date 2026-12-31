import { afterEach, describe, expect, it } from 'vitest';
import { toolVersions } from './tool-versions.mts';
import { createFakeProjects } from '../test-support/fake-project.mts';
import { JSCPD_VERSION } from '../../../../core/tooling/jscpd/token-copies/token-copies.mts';

const fakes = createFakeProjects();

afterEach(fakes.cleanup);

function answer(tool: string, args: readonly string[]) {
  const command = [tool, ...args].join(' ');
  const missing = command.includes('import-linter');
  return {
    status: missing ? 1 : 0,
    signal: undefined,
    stdout: command.includes('lint-imports') ? '2.3\n' : '1.0\n',
    stderr: '',
    error: undefined,
  };
}

describe('the versions of the tools', () => {
  it('asks lint-imports when the import-linter package has no metadata', () => {
    const root = fakes.project({ '.importlinter': '[importlinter]\n' }, { tools: [] });
    const { context } = fakes.contextFor(
      root,
      { environment: 'path', testRunner: 'unittest', typeChecker: 'mypy' },
      { spawn: answer },
    );

    expect(toolVersions(context)).toBe(
      `ruff@1.0;mypy@1.0;coverage@1.0;unittest;jscpd@${JSCPD_VERSION};import-linter@2.3`,
    );
  });
});
