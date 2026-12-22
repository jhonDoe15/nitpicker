import { describe, expect, it } from 'vitest';
import { initWith, readText, useProjects } from '../../../core/init/test-support/projects.mts';

const project = useProjects();
const MAIN = 'package main\n\nfunc main() {}\n';
const GO_MOD = 'module example.com/shop\n\ngo 1.22\n\ntoolchain go1.23.1\n';
const WORKFLOW = '.github/workflows/nitpicker.yml';

async function initialized(root: string) {
  const result = await initWith({ currentProjectRoot: root }, '--ci', 'github');
  expect(result.stderrText).toBe('');
  return result.stdoutText;
}

describe('init in a Go module', () => {
  it('describes a Go project, what it needs, and writes the Go preset', async () => {
    const root = project({ 'go.mod': GO_MOD, 'main.go': MAIN }, { repository: true });

    const printed = await initialized(root);

    expect(printed).toContain('nitpicker init: Go, module example.com/shop (preset "go")');
    expect(printed).toContain('go.mod asks for Go 1.22 (toolchain go1.23.1).');
    expect(printed).toContain('Needs Go on the PATH.');
    expect(printed).toContain('--skill nitpicker-go');
    expect(printed).not.toContain('Java');
    expect(JSON.parse(readText(root, 'nitpicker.config.json'))).toEqual({ preset: 'go' });
  });

  it('writes a workflow that sets up Go from go.mod and lets it fetch a newer toolchain', async () => {
    const root = project({ 'go.mod': GO_MOD, 'main.go': MAIN }, { repository: true });

    await initialized(root);
    const workflow = readText(root, WORKFLOW);

    expect(workflow).toContain('uses: actions/setup-go@v7.1.0');
    expect(workflow).toContain('go-version-file: go.mod\n');
    expect(workflow).toContain('GOTOOLCHAIN=auto');
    expect(workflow).toContain('package: nitpicker@');
    expect(workflow).not.toContain('setup-java');
    expect(workflow).not.toContain('cache-dependency-path');
  });

  it.each([
    ['go.sum', { 'svc/go.sum': '' }, 'svc/go.sum'],
    ['go.mod when the module has no go.sum', {}, 'svc/go.mod'],
  ])('keys the cache of a module in a subfolder on its %s', async (_name, extra, keyed) => {
    const root = project(
      { 'svc/go.mod': GO_MOD, 'svc/main.go': MAIN, ...extra },
      { repository: true },
    );

    await initWith({ currentProjectRoot: `${root}/svc` }, '--ci', 'github');
    const workflow = readText(root, '.github/workflows/nitpicker-svc.yml');

    expect(workflow).toContain('go-version-file: svc/go.mod');
    expect(workflow).toContain(`cache-dependency-path: ${keyed}`);
  });

  it('sets the toolchain mode after every module has set up Go in a monorepo', async () => {
    const root = project(
      {
        'nitpicker.config.json': JSON.stringify({
          projects: [
            { path: 'api', preset: 'go' },
            { path: 'worker', preset: 'go' },
          ],
        }),
        'api/go.mod': GO_MOD,
        'api/main.go': MAIN,
        'worker/go.mod': 'module example.com/worker\n\ngo 1.27\n',
        'worker/main.go': MAIN,
      },
      { repository: true },
    );

    const printed = await initialized(root);
    const workflow = readText(root, WORKFLOW);

    expect(printed).not.toContain('Java');
    expect(workflow).toContain('go-version-file: api/go.mod');
    expect(workflow).toContain('go-version-file: worker/go.mod');
    expect(workflow.indexOf('GOTOOLCHAIN=auto')).toBeGreaterThan(
      workflow.lastIndexOf('actions/setup-go'),
    );
  });
});
