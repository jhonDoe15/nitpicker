import { existsSync, globSync, readdirSync, statSync, utimesSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { analyzeRustSnapshot } from '../rust-runner.mts';
import {
  commitBranch,
  createWorkspace,
  gate,
  removeWorkspace,
  committedRepository,
} from '../../../../core/test-support/gate-repository.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import { CRATE_FILES, PANICKING_LOOKUP, TESTED_LOOKUP } from './test-support/rust-fixtures.mts';

await loadLanguages(['rust']);

const rustE2eEnabled = process.env['NITPICKER_RUST_E2E'] === '1';
const temporaryRoot = temporaryRootMaker('rust-reuse-');
const UNTESTED_LOOKUP = TESTED_LOOKUP.split('#[cfg(test)]', 1).join('');
const EARLIER = new Date('2026-01-01T00:00:00Z');

const WITH_DEPENDENCY = {
  ...CRATE_FILES,
  'Cargo.toml': `${CRATE_FILES['Cargo.toml'] ?? ''}itoa = "1"\n`,
  'src/lib.rs': 'pub mod lookup;\npub mod price;\n',
};

type Project = { readonly liveRoot: string; readonly cache: string };

function checkout(lookup: string): string {
  const root = temporaryRoot();
  writeFiles(root, { ...WITH_DEPENDENCY, 'src/lookup.rs': lookup });
  return root;
}

function checkedOutEarlier(lookup: string): string {
  const root = checkout(lookup);
  for (const file of Object.keys(WITH_DEPENDENCY).concat('src/lookup.rs')) {
    utimesSync(path.join(root, file), EARLIER, EARLIER);
  }
  return root;
}

function analyze({ liveRoot, cache }: Project, projectRoot: string, part = 'rust'): string[] {
  const { findings } = analyzeRustSnapshot({
    projectRoot,
    part,
    policy: { liveRoot },
    environment: { ...process.env, XDG_CACHE_HOME: cache, CARGO_TARGET_DIR: undefined },
  });
  return findings.map(({ tool, rule, path: file }) => `${tool}/${rule} ${file}`);
}

function ofTool(findings: readonly string[], tool: string): string[] {
  return findings.filter((finding) => finding.startsWith(`${tool}/`));
}

function builtDependencies({ cache }: Project): Map<string, number> {
  const pattern = '**/{.fingerprint/itoa-*,build/itoa/*/fingerprint}/invoked.timestamp';
  const folder = path.join(cache, 'nitpicker', 'cargo-target');
  return new Map(
    globSync(pattern, { cwd: folder }).map((file) => [
      file,
      statSync(path.join(folder, file)).mtimeMs,
    ]),
  );
}

function project(): Project {
  return { liveRoot: temporaryRoot(), cache: temporaryRoot() };
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe.skipIf(!rustE2eEnabled)('two comparison runs of one project', () => {
  it('build in the same folders', async () => {
    const workspace = createWorkspace();
    try {
      const crate = committedRepository(workspace, CRATE_FILES);
      commitBranch(crate, 'looked-up', { 'src/lookup.rs': TESTED_LOOKUP });
      const cache = path.join(workspace, 'cache');
      vi.stubEnv('XDG_CACHE_HOME', cache);
      const folders = () => readdirSync(path.join(cache, 'nitpicker', 'cargo-target'));

      await gate(crate, 'looked-up', process.env);
      const first = folders();
      await gate(crate, 'looked-up', process.env);

      expect(first).toHaveLength(1);
      expect(folders()).toEqual(first);
    } finally {
      removeWorkspace(workspace);
    }
  });
});

describe.skipIf(!rustE2eEnabled)('the Rust builds of two checkouts of one project', () => {
  it('share the dependencies, and report the lints of their own code', () => {
    const own = project();

    const first = analyze(own, checkout(PANICKING_LOOKUP));
    const built = builtDependencies(own);
    const second = analyze(own, checkedOutEarlier(UNTESTED_LOOKUP));

    expect(ofTool(first, 'clippy')).toEqual(['clippy/unwrap_used src/lookup.rs']);
    expect(ofTool(second, 'clippy')).toEqual([]);
    expect(built.size).toBe(1);
    expect(builtDependencies(own)).toEqual(built);
  });

  it('share the dependencies, and count the coverage of their own tests', () => {
    const own = project();
    const uncovered = 'coverage/changed-branch-coverage src/lookup.rs';

    const first = analyze(own, checkout(TESTED_LOOKUP), 'rust-tests');
    const built = builtDependencies(own);
    const second = analyze(own, checkedOutEarlier(UNTESTED_LOOKUP), 'rust-tests');

    expect(first).toEqual([]);
    expect(second).toEqual([uncovered]);
    expect(built.size).toBe(1);
    expect(builtDependencies(own)).toEqual(built);
    expect(existsSync(path.join(own.liveRoot, 'target'))).toBe(false);
  });

  it('stay apart when the project builds on a package outside its workspace', () => {
    const own = project();
    function withHelper(helper: string): string {
      const root = checkout(TESTED_LOOKUP);
      writeFiles(root, {
        'Cargo.toml': `${CRATE_FILES['Cargo.toml'] ?? ''}helper = { path = "helper" }\n`,
        'src/lookup.rs': '/// One.\n#[must_use]\npub fn one() -> u8 {\n    helper::one()\n}\n',
        'helper/Cargo.toml': '[package]\nname = "helper"\nversion = "0.1.0"\nedition = "2021"\n',
        'helper/src/lib.rs': helper,
      });
      return root;
    }
    const broken = withHelper('');
    const working = withHelper('/// One.\n#[must_use]\npub fn one() -> u8 {\n    1\n}\n');

    expect(analyze(own, working)).toEqual([]);
    expect(ofTool(analyze(own, broken), 'build')).toEqual(['build/compile-error src/lookup.rs']);
  });
});
