import { chmodSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../core/test-support/temporary-roots.mts';
import { runRustCli } from './rust-runner.mts';
import { ENGINE_UNAVAILABLE_RULE } from '../../../shared/engine/notices/engine-notices.mts';
import { findEngine } from '../../../shared/engine/engine-binary.mts';
import { fieldOf, listOf, parseJson } from '../../../shared/values/readers.mts';

const temporaryRoot = temporaryRootMaker('rust-runner-cli-');
const PART_ERROR =
  'Rust analyzer failed: --part must be one of: rust, rust-tests, mutation, rust-dependencies\n';

function project(): string {
  const root = temporaryRoot();
  writeFiles(root, { 'src/lib.rs': 'pub fn a() -> i32 {\n    b().unwrap()\n}\n' });
  return root;
}

function run(
  commandArguments: readonly string[],
  environment: Record<string, string> = {},
): { code: number; errors: string } {
  const errors: string[] = [];
  const code = runRustCli({
    commandArguments,
    stdout: { write: () => true },
    stderr: { write: (text) => errors.push(text) },
    environment,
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

  it('builds in the folder of the live project', () => {
    const [liveRoot, cache] = [temporaryRoot(), temporaryRoot()];
    const builds = path.join(cache, 'nitpicker', 'cargo-target');

    for (const checkout of [project(), project()]) {
      run(['--project-root', checkout, '--live-root', liveRoot, '--build', 'off'], {
        XDG_CACHE_HOME: cache,
      });
    }

    expect(
      readdirSync(builds).map((name) =>
        readFileSync(path.join(builds, name, 'source-folder'), 'utf8'),
      ),
    ).toEqual([liveRoot]);
  });

  it.skipIf(process.platform === 'win32' || findEngine({}) === undefined)(
    "reports a failed helper step under the step's own tool",
    () => {
      const wrapper = path.join(temporaryRoot(), 'engine.sh');
      writeFileSync(
        wrapper,
        `#!/bin/sh\ncase "$*" in *--test-files*) exit 9;; esac\nexec '${String(findEngine({}))}' "$@"\n`,
      );
      chmodSync(wrapper, 0o755);
      const output: string[] = [];

      runRustCli({
        commandArguments: ['--project-root', project(), '--build', 'off'],
        stdout: { write: (text) => output.push(text) },
        stderr: { write: () => true },
        environment: {
          ...process.env,
          NITPICKER_ENGINE: wrapper,
          XDG_CACHE_HOME: temporaryRoot(),
        },
      });

      const failed = listOf(fieldOf(parseJson(output.join('')), 'findings')).filter(
        (found) => fieldOf(found, 'rule') === ENGINE_UNAVAILABLE_RULE,
      );
      expect(failed.map((found) => fieldOf(found, 'tool'))).toEqual(['structure']);
    },
  );

  it('needs a project root', () => {
    const { code, errors } = run([]);

    expect(code).toBe(2);
    expect(errors).toMatch(
      /^Rust analyzer failed: Usage: nitpicker rust-analysis --project-root <directory> .*$/su,
    );
  });
});
