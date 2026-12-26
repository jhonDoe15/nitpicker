import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { initWith, readText, useProjects } from '../../../core/init/test-support/projects.mts';
import { fieldOf, parseJson, textOf } from '../../../shared/values/readers.mts';

const project = useProjects();
const MAIN = 'package main\n\nfunc main() {}\n';
const GO_MOD = 'module example.com/shop\n\ngo 1.22\n\ntoolchain go1.23.1\n';
const WORKFLOW = '.github/workflows/nitpicker.yml';
const VERSION = textOf(fieldOf(parseJson(readFileSync('package.json', 'utf8')), 'version'));
const DESCRIPTION = [
  'nitpicker init: Go, module example.com/shop (preset "go")',
  'go.mod asks for Go 1.22 (toolchain go1.23.1).',
  '',
  [
    'Needs Go on the PATH. The lint program needs Go 1.27: an older go downloads it on the first run,',
    'with GOTOOLCHAIN=auto and network access. The race detector needs cgo and a C compiler;',
    'without them nitpicker reports that races were not checked.',
  ].join(' '),
  '',
  'created nitpicker.config.json',
  '',
  'Install the agent skill:',
  `  npx skills add jhonDoe15/nitpicker#v${VERSION} --skill nitpicker-go`,
  '',
  'To add the agent guidance to AGENTS.md, run: npx nitpicker init --agents-md',
  `created ${WORKFLOW}`,
  '',
  'Then run `npx nitpicker` to check a change, or `npx nitpicker --all` to survey the whole project.',
  '',
].join('\n');
const GENERATED_WORKFLOW = [
  'name: nitpicker',
  '',
  'on:',
  '  pull_request:',
  '',
  'permissions:',
  '  contents: read',
  '',
  'jobs:',
  '  nitpicker:',
  '    runs-on: ubuntu-latest',
  '    steps:',
  '      - uses: actions/checkout@v7.0.1',
  '        with:',
  '          fetch-depth: 0',
  '      - uses: actions/setup-node@v7.1.0',
  '        with:',
  '          node-version: 24',
  '      - uses: actions/setup-go@v7.1.0',
  '        with:',
  '          go-version-file: go.mod',
  '      - run: "echo \\"GOTOOLCHAIN=auto\\" >> \\"$GITHUB_ENV\\""',
  '      - name: nitpicker',
  `        uses: jhonDoe15/nitpicker@v${VERSION}`,
  '        with:',
  `          package: nitpicker@${VERSION}`,
  "          node-version: ''",
  '          install-command: none',
  '',
].join('\n');

async function initialized(root: string) {
  const result = await initWith({ currentProjectRoot: root }, '--ci', 'github');
  expect(result.stderrText).toBe('');
  return result.stdoutText;
}

describe('init in a Go module', () => {
  it('describes a Go project, what it needs, and writes the Go preset', async () => {
    const root = project({ 'go.mod': GO_MOD, 'main.go': MAIN }, { repository: true });

    const printed = await initialized(root);

    expect(printed).toBe(DESCRIPTION);
    expect(JSON.parse(readText(root, 'nitpicker.config.json'))).toEqual({ preset: 'go' });
  });

  it('writes a workflow that sets up Go from go.mod and lets it fetch a newer toolchain', async () => {
    const root = project({ 'go.mod': GO_MOD, 'main.go': MAIN }, { repository: true });

    await initialized(root);
    const workflow = readText(root, WORKFLOW);

    expect(workflow).toBe(GENERATED_WORKFLOW);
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

    expect(workflow.match(/(?:go-version-file|cache-dependency-path): \S+/gu)).toEqual([
      'go-version-file: svc/go.mod',
      `cache-dependency-path: ${keyed}`,
    ]);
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
    expect(workflow.match(/go-version-file: \S+/gu)).toEqual([
      'go-version-file: api/go.mod',
      'go-version-file: worker/go.mod',
    ]);
    expect(workflow.indexOf('GOTOOLCHAIN=auto')).toBeGreaterThan(
      workflow.lastIndexOf('actions/setup-go'),
    );
  });
});
