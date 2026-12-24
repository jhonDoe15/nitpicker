import { chmodSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../shared/test-support/temp-projects.mts';
import { pythonDoctor } from './python-doctor.mts';

const projectWith = useTempProjects('nitpicker-python-doctor-');
const OVERRIDE = '"python.environment" in the config';

function projectWithTools(tools: Readonly<Record<string, string>>) {
  const root = projectWith(
    Object.fromEntries(
      Object.entries(tools).map(([tool, body]) => [`env/bin/${tool}`, `#!/bin/sh\n${body}\n`]),
    ),
  );
  for (const tool of Object.keys(tools)) {
    chmodSync(path.join(root, 'env/bin', tool), 0o755);
  }
  return root;
}

const doctorOf = (projectRoot: string) =>
  pythonDoctor({ projectRoot, config: { python: { environment: 'env' } }, environment: {} });

describe.skipIf(process.platform === 'win32')('pythonDoctor', () => {
  it('reports the environment and then the interpreter when every tool starts', () => {
    const root = projectWithTools({
      python: 'echo "Python 3.12.1"',
      ruff: 'exit 0',
      coverage: 'exit 0',
    });

    expect(doctorOf(root)).toEqual([
      { name: 'Python environment', override: OVERRIDE, status: 'ok', found: 'venv' },
      {
        name: 'Python',
        override: OVERRIDE,
        status: 'ok',
        found: `3.12.1 (${path.join(root, 'env/bin/python')})`,
      },
    ]);
  });

  it('names the tools that cannot start and checks no interpreter', () => {
    const root = projectWithTools({ python: 'exit 0', ruff: 'exit 1', coverage: 'exit 2' });

    expect(doctorOf(root)).toEqual([
      {
        name: 'Python environment',
        override: OVERRIDE,
        status: 'problem',
        found: 'venv: ruff, coverage cannot start',
      },
    ]);
  });
});
