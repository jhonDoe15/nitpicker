import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { initWith, readText, useProjects } from '../../../core/init/test-support/projects.mts';
import { fieldOf, parseJson, textOf } from '../../../shared/values/readers.mts';

const project = useProjects();
const PACKAGE = '[package]\nname = "shop"\nversion = "0.1.0"\nedition = "2021"\n';
const LIB = 'pub fn one() -> u8 {\n    1\n}\n';
const WORKFLOW = '.github/workflows/nitpicker.yml';
const VERSION = textOf(fieldOf(parseJson(readFileSync('package.json', 'utf8')), 'version'));
const DESCRIPTION = [
  'nitpicker init: Rust, Cargo (preset "rust")',
  '',
  [
    'Needs Rust 1.74 or newer with cargo, clippy and rustfmt. The tests, mutation and dependency checks',
    'also need cargo-llvm-cov (with the llvm-tools-preview component), cargo-mutants, cargo-deny and',
    'cargo-machete, and use cargo-nextest for test times when it is there. Install each with',
    'cargo install <tool> --locked.',
  ].join(' '),
  '',
  'created nitpicker.config.json',
  '',
  'Install the agent skill:',
  `  npx skills add jhonDoe15/nitpicker#v${VERSION} --skill nitpicker-rust`,
  '',
  'To add the agent guidance to AGENTS.md, run: npx nitpicker init --agents-md',
  `created ${WORKFLOW}`,
  '',
  'Then run `npx nitpicker` to check a change, or `npx nitpicker --all` to survey the whole project.',
  '',
].join('\n');

describe('nitpicker init in a Rust project', () => {
  it('describes a Cargo project and installs its tools in the CI job', async () => {
    const root = project({ 'Cargo.toml': PACKAGE, 'src/lib.rs': LIB }, { repository: true });

    const result = await initWith({ currentProjectRoot: root }, '--ci', 'github');

    expect(result).toEqual({ exitCode: 0, stderrText: '', stdoutText: DESCRIPTION });
    const workflow = readText(root, WORKFLOW);
    expect(workflow).toContain(
      [
        '      - uses: taiki-e/install-action@v2.77.0',
        '        with:',
        '          tool: cargo-llvm-cov@0.9.4,cargo-nextest,cargo-mutants,cargo-deny@0.22.3,cargo-machete',
        '      - run: rustup toolchain install',
        '      - run: rustup component add clippy rustfmt llvm-tools-preview',
      ].join('\n'),
    );
    expect(workflow).not.toContain('setup-java');
  });
});
