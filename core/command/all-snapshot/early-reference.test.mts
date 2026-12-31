import { afterEach, describe, expect, it, vi } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import {
  finding,
  findingLine,
  policy,
} from '../../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { serviceMonorepoFiles } from '../../projects/run/test-support/service-monorepo.mts';
import { useMonorepoFixtures } from '../../projects/run/test-support/monorepo-harness.mts';
import { referenceBuild } from '../../../shared/reference/ahead/build-ahead.mts';
import { fakeAnalyzer, useCliFixtures } from '../test-support/cli-harness.mts';

const { createRepository, makeOutputRoot } = useCliFixtures(nitpickerCli);
const monorepo = useMonorepoFixtures();

function spies() {
  return {
    allow: vi.spyOn(referenceBuild, 'allow'),
    start: vi.spyOn(referenceBuild, 'start'),
    built: vi.spyOn(referenceBuild, 'built'),
  };
}

async function snapshotOf(
  files: Readonly<Record<string, string>>,
  extra: string[] = [],
  written: (text: string) => void = () => {},
) {
  const repository = createRepository({ 'quality-policy.json': policy(), ...files });
  const output = captureOutput();
  return await nitpickerCli({
    arguments_: ['--all', '--output', makeOutputRoot(), ...extra],
    environment: {},
    currentProjectRoot: repository.root,
    snapshotAnalyzers: [fakeAnalyzer()],
    stdout: {
      write(text: string) {
        written(text);
        return output.stdout.write(text);
      },
    },
    stderr: output.stderr,
  });
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('building the rule reference ahead of an --all run', () => {
  it('starts it when an analyzer reports a finding, and waits for it', async () => {
    const { allow, start, built } = spies();
    await snapshotOf({ 'src/a.ts': findingLine(finding()) });
    expect(allow).toHaveBeenCalledOnce();
    expect(start).toHaveBeenCalledWith();
    expect(built).toHaveBeenCalledOnce();
  });

  it('writes nothing about the findings before the build has ended', async () => {
    const order: string[] = [];
    vi.spyOn(referenceBuild, 'built').mockImplementation(
      () =>
        new Promise((resolve) => {
          setTimeout(() => {
            order.push('built');
            resolve();
          }, 200);
        }),
    );
    await snapshotOf({ 'src/a.ts': findingLine(finding()) }, [], () => order.push('written'));
    expect(order.slice(0, 2)).toEqual(['built', 'written']);
  });

  it('does not allow it for a run limited to some paths', async () => {
    const { allow } = spies();
    await snapshotOf({ 'src/a.ts': 'export {};\n' }, ['src']);
    expect(allow).not.toHaveBeenCalled();
  });

  it('does not start it when there is nothing to label', async () => {
    const { start } = spies();
    expect(await snapshotOf({ 'src/a.ts': 'export {};\n' })).toBe(0);
    expect(start).not.toHaveBeenCalled();
  });

  it('does not allow it for a run that fails before its analyzers', async () => {
    const { allow } = spies();
    expect(await snapshotOf({}, ['--analyzer', 'no-such-analyzer'])).toBe(2);
    expect(allow).not.toHaveBeenCalled();
  });

  it('does not allow it for the projects of a monorepo', async () => {
    const { allow } = spies();
    const root = monorepo.repository(serviceMonorepoFiles({}));
    const result = await monorepo.run(root, ['--all'], { withoutBase: true });
    expect(result.headings).toHaveLength(3);
    expect(allow).not.toHaveBeenCalled();
  });
});
