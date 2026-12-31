import { describe, expect, it } from 'vitest';
import { packageVersion } from '../../help/package-version.mts';
import { DEFAULT_PRESET, loadAllLanguages } from '../../languages/language-table.mts';
import { inspectRepository } from '../../projects/plan/inspect.mts';
import { init, readText, useProjects } from '../test-support/projects.mts';

await loadAllLanguages();

const createProject = useProjects();
const CONFIG = 'nitpicker.config.json';
const WORKFLOW = '.github/workflows/nitpicker.yml';

const WEB = {
  'web/package.json': '{"name":"web"}\n',
  'web/src/index.ts': 'export const value = 1;\n',
};

function crate(folder: string): Record<string, string> {
  return {
    [`${folder}/Cargo.toml`]: '[package]\nname = "inner"\nversion = "0.1.0"\nedition = "2021"\n',
    [`${folder}/src/lib.rs`]: 'pub fn value() {}\n',
  };
}

async function initialized(files: Record<string, string>) {
  const root = createProject(files, { repository: true });
  const result = await init(root, '--ci', 'github');
  return { root, result };
}

function projectsOf(root: string): unknown {
  return JSON.parse(readText(root, CONFIG));
}

function normalizedWorkflow(root: string): string {
  return readText(root, WORKFLOW)
    .replaceAll(packageVersion(), '<version>')
    .replace(/(uses: [\w-]+\/[\w-]+)@v[\d.]+/gu, '$1@<pin>')
    .replace(/(tool: )[^\n]+/gu, '$1<cargo-tools>');
}

function workflow(setup: readonly string[]): string {
  return [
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
    '      - uses: actions/checkout@<pin>',
    '        with:',
    '          fetch-depth: 0',
    '      - uses: actions/setup-node@<pin>',
    '        with:',
    '          node-version: 24',
    ...setup,
    '      - name: nitpicker',
    '        uses: jhonDoe15/nitpicker@v<version>',
    '        with:',
    '          package: nitpicker@<version>',
    "          node-version: ''",
    '          install-command: none',
    '',
  ].join('\n');
}

function summaryLines(stdoutText: string): string[] {
  const all = stdoutText.split('\n');
  return [all[0] ?? '', ...all.filter((line) => /^[^\s].*\(preset "[^"]+"\)$/u.test(line))];
}

const RUST_STEPS = [
  '      - uses: taiki-e/install-action@<pin>',
  '        with:',
  '          tool: <cargo-tools>',
  '      - run: rustup toolchain install',
  '        working-directory: crate',
  '      - run: rustup component add clippy rustfmt llvm-tools-preview',
  '        working-directory: crate',
];

const WEB_STEPS = ['      - run: npm install', '        working-directory: web'];

describe('init in a repository with no workspace declaration', () => {
  it('sets up a Rust crate beside a TypeScript folder', async () => {
    const { root, result } = await initialized({ ...WEB, ...crate('crate') });

    expect(result.exitCode).toBe(0);
    expect(projectsOf(root)).toEqual({
      projects: [
        { path: 'crate', preset: 'rust' },
        { path: 'web', preset: DEFAULT_PRESET },
      ],
    });
    expect(normalizedWorkflow(root)).toBe(workflow([...RUST_STEPS, ...WEB_STEPS]));
    expect(summaryLines(result.stdoutText)).toEqual([
      'nitpicker init: a monorepo of 2 projects, found from their project files',
      'crate: Rust, Cargo (preset "rust")',
      'web: TypeScript, npm, Vitest (preset "typescript")',
    ]);
  });

  it('sets up a Go module beside a TypeScript folder', async () => {
    const { root, result } = await initialized({
      ...WEB,
      'svc/go.mod': 'module example.com/svc\n\ngo 1.24\n',
      'svc/a.go': 'package svc\n',
    });

    expect(result.exitCode).toBe(0);
    expect(projectsOf(root)).toEqual({
      projects: [
        { path: 'svc', preset: 'go' },
        { path: 'web', preset: DEFAULT_PRESET },
      ],
    });
    expect(normalizedWorkflow(root)).toBe(
      workflow([
        '      - uses: actions/setup-go@<pin>',
        '        with:',
        '          go-version-file: svc/go.mod',
        '          cache-dependency-path: svc/go.mod',
        '      - run: "echo \\"GOTOOLCHAIN=auto\\" >> \\"$GITHUB_ENV\\""',
        '        working-directory: svc',
        ...WEB_STEPS,
      ]),
    );
    expect(summaryLines(result.stdoutText)).toEqual([
      'nitpicker init: a monorepo of 2 projects, found from their project files',
      'svc: Go, module example.com/svc (preset "go")',
      'web: TypeScript, npm, Vitest (preset "typescript")',
    ]);
  });

  it('initializes a lone nested crate', async () => {
    const { root, result } = await initialized(crate('crate'));

    expect(result.exitCode).toBe(0);
    expect(projectsOf(root)).toEqual({ projects: [{ path: 'crate', preset: 'rust' }] });
    expect(normalizedWorkflow(root)).toBe(workflow(RUST_STEPS));
    expect(summaryLines(result.stdoutText)).toEqual([
      'nitpicker init: a monorepo of 1 projects, found from their project files',
      'crate: Rust, Cargo (preset "rust")',
    ]);
  });

  it('initializes a nested Cargo workspace that later runs expand to its members', async () => {
    const { root, result } = await initialized({
      ...WEB,
      'svc/Cargo.toml': '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n',
      ...crate('svc/crates/a'),
      ...crate('svc/crates/b'),
    });

    expect(result.exitCode).toBe(0);
    expect(projectsOf(root)).toEqual({
      projects: [
        { path: 'svc', preset: 'rust' },
        { path: 'web', preset: DEFAULT_PRESET },
      ],
    });
    const planned = inspectRepository({ root }).plan?.projects.map(({ path, preset }) => ({
      path,
      preset,
    }));
    expect(planned).toEqual([
      { path: 'svc/crates/a', preset: 'rust' },
      { path: 'svc/crates/b', preset: 'rust' },
      { path: 'web', preset: DEFAULT_PRESET },
    ]);
  });
});
