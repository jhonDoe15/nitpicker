import { existsSync, globSync, readdirSync, readFileSync, statSync, utimesSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { runCli } from '../../../../core/cli.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { analyzeRustSnapshot } from '../rust-runner.mts';
import {
  commitBranch,
  createWorkspace,
  gate,
  removeWorkspace,
  committedRepository,
} from '../../../../core/test-support/gate-repository.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import {
  CRATE_FILES,
  PANICKING_LOOKUP,
  TESTED_LOOKUP,
  UNWRAPPING_MAIN,
  WORKSPACE_FILES,
} from './test-support/rust-fixtures.mts';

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

type Side = { readonly part?: string; readonly snapshot?: 'base' | 'head' };

function analyze(
  { liveRoot, cache }: Project,
  projectRoot: string,
  { part = 'rust', snapshot = 'head' }: Side = {},
): string[] {
  const { findings } = analyzeRustSnapshot({
    projectRoot,
    part,
    policy: { liveRoot, snapshot },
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

function memberFingerprints(cache: string, crate: string): Map<string, number> {
  const folder = path.join(cache, 'nitpicker', 'cargo-target');
  const pattern = `**/{.fingerprint/${crate}-*,build/${crate}/*/fingerprint}/invoked.timestamp`;
  return new Map(
    globSync(pattern, { cwd: folder }).map((file) => [
      file,
      statSync(path.join(folder, file)).mtimeMs,
    ]),
  );
}

async function allQuickFindings(
  root: string,
  cache: string,
  reports: string,
): Promise<readonly string[]> {
  const sink = { write: () => undefined };
  await runCli({
    arguments_: ['--all', '--quick', '--no-cache', '--output', reports],
    environment: {
      ...process.env,
      XDG_CACHE_HOME: cache,
      CARGO_TARGET_DIR: undefined,
      NO_COLOR: '1',
    },
    currentProjectRoot: root,
    stdout: sink,
    stderr: sink,
    progress: sink,
  });
  const findingsFile = path.join(reports, 'findings.json');
  const entries = existsSync(findingsFile)
    ? listOf(parseJson(readFileSync(findingsFile, 'utf8')))
    : globSync('**/findings.json', { cwd: reports }).flatMap((file) =>
        listOf(parseJson(readFileSync(path.join(reports, file), 'utf8'))),
      );
  return entries
    .map(
      (entry) =>
        `${textOf(fieldOf(entry, 'tool'))}/${textOf(fieldOf(entry, 'rule'))} ${textOf(fieldOf(entry, 'path'))}`,
    )
    .toSorted();
}

describe.skipIf(!rustE2eEnabled)('repeated --all runs of a Rust workspace', () => {
  it('reuse the head checkout so unchanged workspace members are not compiled again', async () => {
    const workspace = createWorkspace();
    try {
      const repo = committedRepository(workspace, {
        ...WORKSPACE_FILES,
        'crates/cli/src/main.rs': UNWRAPPING_MAIN,
      });
      const cache = path.join(workspace, 'cache');

      const first = await allQuickFindings(repo, cache, path.join(workspace, 'reports-1'));
      const coreBuilt = memberFingerprints(cache, 'core-lib');
      const cliBuilt = memberFingerprints(cache, 'cli');
      expect(first.some((row) => row.includes('clippy/unwrap_used'))).toBe(true);
      expect(coreBuilt.size).toBeGreaterThan(0);
      expect(cliBuilt.size).toBeGreaterThan(0);

      const second = await allQuickFindings(repo, cache, path.join(workspace, 'reports-2'));
      expect(second).toEqual(first);
      expect(memberFingerprints(cache, 'core-lib')).toEqual(coreBuilt);
      expect(memberFingerprints(cache, 'cli')).toEqual(cliBuilt);

      writeFiles(repo, { 'crates/cli/src/main.rs': 'fn main() {\n    println!("clean");\n}\n' });
      const third = await allQuickFindings(repo, cache, path.join(workspace, 'reports-3'));
      const cliDirtyBuilt = memberFingerprints(cache, 'cli');
      expect(third.some((row) => row.includes('clippy/unwrap_used'))).toBe(false);
      expect(memberFingerprints(cache, 'core-lib')).toEqual(coreBuilt);

      const thirdRepeat = await allQuickFindings(repo, cache, path.join(workspace, 'reports-3b'));
      expect(thirdRepeat).toEqual(third);
      expect(memberFingerprints(cache, 'core-lib')).toEqual(coreBuilt);
      expect(memberFingerprints(cache, 'cli')).toEqual(cliDirtyBuilt);

      writeFiles(repo, { 'crates/cli/src/main.rs': UNWRAPPING_MAIN });
      const fourth = await allQuickFindings(repo, cache, path.join(workspace, 'reports-4'));
      expect(fourth).toEqual(first);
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

    const first = analyze(own, checkout(TESTED_LOOKUP), { part: 'rust-tests' });
    const built = builtDependencies(own);
    const second = analyze(own, checkedOutEarlier(UNTESTED_LOOKUP), {
      part: 'rust-tests',
    });

    expect(first).toEqual([]);
    expect(second).toEqual([uncovered]);
    expect(built.size).toBe(1);
    expect(builtDependencies(own)).toEqual(built);
    expect(existsSync(path.join(own.liveRoot, 'target'))).toBe(false);
  });

  it('are the same for the base and the head, with the generated code of each side', () => {
    const own = project();
    function generating(made: string): string {
      const root = checkout(
        'include!(concat!(env!("OUT_DIR"), "/lookup.rs"));\n\n/// The made number.\n#[must_use]\npub fn made() -> u8 {\n    MADE\n}\n',
      );
      writeFiles(root, {
        'made.txt': made,
        'build.rs': [
          'fn main() {',
          '    println!("cargo::rerun-if-changed=made.txt");',
          '    let folder = std::env::var("OUT_DIR").expect("cargo sets it");',
          '    std::fs::copy("made.txt", format!("{folder}/lookup.rs")).expect("copied");',
          '}',
          '',
        ].join('\n'),
      });
      for (const file of ['made.txt', 'build.rs', 'src/lookup.rs']) {
        utimesSync(path.join(root, file), EARLIER, EARLIER);
      }
      return root;
    }
    const works = generating('const MADE: u8 = 1;');
    const broken = generating('const MADE: &str = "one";');
    const errorsOf = (root: string, snapshot: 'base' | 'head') =>
      ofTool(analyze(own, root, { snapshot }), 'build');

    expect(errorsOf(works, 'base')).toEqual([]);
    const built = builtDependencies(own);
    expect(built.size).toBe(1);
    expect(errorsOf(broken, 'head')).toEqual(['build/compile-error src/lookup.rs']);
    expect(errorsOf(works, 'base')).toEqual([]);
    expect(builtDependencies(own)).toEqual(built);
  });

  it('share the test build of the base and the head, but no file that the tests wrote', () => {
    const own = project();
    const root = checkout(TESTED_LOOKUP);
    writeFiles(root, {
      'tests/report.rs': [
        '#[test]',
        'fn writes_the_report() {',
        '    std::fs::create_dir(concat!(env!("CARGO_TARGET_TMPDIR"), "/report")).unwrap();',
        '}',
        '',
      ].join('\n'),
    });

    const base = analyze(own, root, { part: 'rust-tests', snapshot: 'base' });
    const built = builtDependencies(own);
    const head = analyze(own, root, { part: 'rust-tests', snapshot: 'head' });

    expect([base, head]).toEqual([[], []]);
    expect(built.size).toBe(1);
    expect(builtDependencies(own)).toEqual(built);
  });

  it('share the dependencies of the mutation testing, and mutate their own code', () => {
    const own = project();
    const survivors = (root: string) =>
      new Set(analyze(own, root, { part: 'mutation' }).filter((row) => row.includes('lookup')));

    const untested = survivors(checkout(UNTESTED_LOOKUP));
    const built = builtDependencies(own);
    const tested = survivors(checkedOutEarlier(TESTED_LOOKUP));

    expect([...untested]).toEqual(['mutation/mutant-survived src/lookup.rs']);
    expect([...tested]).toEqual([]);
    expect(built.size).toBe(1);
    expect(builtDependencies(own)).toEqual(built);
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
