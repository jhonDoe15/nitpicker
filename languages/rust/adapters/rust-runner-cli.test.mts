import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../core/test-support/temporary-roots.mts';
import { runRustCli } from './rust-runner.mts';

const temporaryRoot = temporaryRootMaker('rust-runner-cli-');
const PART_ERROR =
  'Rust analyzer failed: --part must be one of: rust, rust-tests, mutation, rust-dependencies\n';

function project(): string {
  const root = temporaryRoot();
  writeFiles(root, { 'src/lib.rs': 'pub fn a() -> i32 {\n    b().unwrap()\n}\n' });
  return root;
}

function run(commandArguments: readonly string[]): { code: number; errors: string } {
  const errors: string[] = [];
  const code = runRustCli({
    commandArguments,
    stdout: { write: () => true },
    stderr: { write: (text) => errors.push(text) },
    environment: {},
  });
  return { code, errors: errors.join('') };
}

describe('runRustCli', () => {
  it('refuses a part it does not know', () => {
    expect(run(['--project-root', project(), '--part', 'lint'])).toEqual({
      code: 2,
      errors: PART_ERROR,
    });
  });

  it('refuses a --part option without a part', () => {
    expect(run(['--project-root', project(), '--part'])).toEqual({ code: 2, errors: PART_ERROR });
  });

  it('refuses nested projects that are not a list of folders', () => {
    expect(run(['--project-root', project(), '--nested-projects', '{}'])).toEqual({
      code: 2,
      errors: 'Rust analyzer failed: --nested-projects must be a JSON array of strings\n',
    });
  });

  it('needs a project root', () => {
    const { code, errors } = run([]);

    expect(code).toBe(2);
    expect(errors).toMatch(
      /^Rust analyzer failed: Usage: nitpicker rust-analysis --project-root <directory> .*$/su,
    );
  });
});
