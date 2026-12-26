import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { enclosingMember } from '../../plan/enclosing.mts';
import { inspectRepository } from '../../plan/inspect.mts';
import { resolveDeclaredProjects } from '../declared-projects.mts';
import { detectProjects } from '../detect.mts';
import { listRepositoryFiles } from '../repository-files.mts';

const git = useGitFixtures();

function repository(files: Record<string, string>): string {
  return git.createGitRepository(files, { prefix: 'nitpicker-cargo-' }).root;
}

function crate(name: string, rest = ''): string {
  return `[package]\nname = "${name}"\nversion = "0.1.0"\n${rest}`;
}

function detected(files: Record<string, string>, submodules: string[] = []): string[] {
  return detectProjects({ root: repository(files), submodules }).entries.map(
    ({ path: folder }) => folder,
  );
}

const VIRTUAL = '[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n';

describe('a Cargo workspace', () => {
  it('finds the members a glob names with a character class', () => {
    const files = {
      'Cargo.toml': '[workspace]\nmembers = ["lib-[ab]"]\n',
      'lib-a/Cargo.toml': crate('a'),
      'lib-b/Cargo.toml': crate('b'),
      'lib-c/Cargo.toml': crate('c'),
    };

    expect(detected(files)).toEqual(['lib-a', 'lib-b']);
  });

  it.each([
    ['python', 'pyproject.toml'],
    ['java', 'pom.xml'],
    ['go', 'go.mod'],
  ])('leaves a %s project at the top in place', (preset, marker) => {
    const root = repository({
      'Cargo.toml': VIRTUAL,
      [marker]: '',
      'crates/core/Cargo.toml': crate('core'),
    });

    const { entries } = detectProjects({ root, rootConfig: { preset } });

    expect(entries.map(({ path: folder }) => folder)).toEqual(['.', 'crates/core']);
  });

  it.each(['rust', 'typescript'])(
    'adds no top project to a virtual manifest under the %s preset',
    (preset) => {
      const root = repository({
        'Cargo.toml': VIRTUAL,
        'package.json': '{}',
        'crates/core/Cargo.toml': crate('core'),
      });

      const { entries } = detectProjects({ root, rootConfig: { preset } });

      expect(entries.map(({ path: folder }) => folder)).toEqual(['crates/core']);
    },
  );

  it('lists the root once when a member depends on it, and nothing for a shared registry version', () => {
    const files = {
      'Cargo.toml': `${crate('top')}[workspace]\nmembers = ["app"]\n[workspace.dependencies]\nserde = "1"\n`,
      'app/Cargo.toml': crate(
        'app',
        '[dependencies]\ntop = { path = ".." }\nserde.workspace = true\n',
      ),
    };

    expect(detected(files)).toEqual(['.', 'app']);
  });

  it('stands for its members, without the root of a virtual manifest', () => {
    const root = repository({
      'Cargo.toml': VIRTUAL,
      'crates/core/Cargo.toml': crate('core'),
      'crates/cli/Cargo.toml': crate('cli'),
      'crates/notes/readme.md': '',
      'crates/cli/deep/Cargo.toml': crate('deep'),
      'tools/Cargo.toml': crate('tools'),
    });

    expect(detectProjects({ root })).toEqual({
      declared: true,
      multiple: true,
      entries: ['crates/cli', 'crates/core'].map((folder) => ({
        path: folder,
        origin: 'Cargo workspace',
        detectedPreset: 'rust',
        workspace: '.',
      })),
    });
  });

  it('includes a root that is a package too', () => {
    expect(
      detected({
        'Cargo.toml': `${crate('root')}\n[workspace]\nmembers = ["./crates/core/"]\n`,
        'crates/core/Cargo.toml': crate('core'),
      }),
    ).toEqual(['.', 'crates/core']);
  });

  it('leaves out excluded folders and all below them, unless a member names one', () => {
    expect(
      detected({
        'Cargo.toml':
          '[workspace]\nmembers = ["crates/*", "old/*", "old/kept"]\nexclude = ["crates/slow", "old"]\n',
        'crates/core/Cargo.toml': crate('core'),
        'crates/slow/Cargo.toml': crate('slow'),
        'old/gone/Cargo.toml': crate('gone'),
        'old/kept/Cargo.toml': crate('kept'),
      }),
    ).toEqual(['crates/core', 'old/kept']);
  });

  it('takes in the path dependencies of its packages, as cargo does', () => {
    expect(
      detected({
        'Cargo.toml': [
          crate('root', '[dependencies]\ncore = { path = "core" }\nserde = "1"\n'),
          '[workspace]\nexclude = ["away"]\n',
          '[workspace.dependencies]\nshared = { path = "shared" }\n',
        ].join('\n'),
        'core/Cargo.toml': crate(
          'core',
          [
            '[dev-dependencies]\nshared = { workspace = true }\naway = { path = "../away" }',
            '[target."cfg(unix)".build-dependencies]\nunix = { path = "../unix" }\n',
          ].join('\n'),
        ),
        'shared/Cargo.toml': crate('shared', '[dependencies]\ncore = { path = "../core" }\n'),
        'unix/Cargo.toml': crate('unix', '[dependencies]\nout = { path = "../../out" }\n'),
        'away/Cargo.toml': crate('away'),
        'alone/Cargo.toml': crate('alone'),
      }),
    ).toEqual(['.', 'core', 'shared', 'unix']);
  });

  it('is one project when it has no member, or its manifest cannot be read', () => {
    expect(detected({ 'Cargo.toml': `${crate('solo')}\n[workspace]\n` })).toEqual([]);
    expect(detected({ 'Cargo.toml': crate('solo'), 'demo/Cargo.toml': crate('demo') })).toEqual([]);
    expect(detected({ 'Cargo.toml': '[workspace', 'a/Cargo.toml': crate('a') })).toEqual([]);
  });

  it('refuses a member that is a submodule', () => {
    expect(() =>
      detected({ 'Cargo.toml': VIRTUAL, 'crates/a/Cargo.toml': crate('a') }, ['crates/vendored']),
    ).toThrow('The Cargo workspace cover crates/vendored, a Git submodule');
  });
});

describe('the plan of a Cargo workspace', () => {
  const files = {
    'nitpicker.config.json': '{"preset":"rust","thresholds":{"crapLimit":7}}',
    'Cargo.toml': `${crate('root')}\n${VIRTUAL}`,
    'crates/py/Cargo.toml': crate('py'),
    'crates/py/pyproject.toml': '[project]\nname = "py"\n',
    'crates/py/nitpicker.config.json': '{}',
    'crates/web/Cargo.toml': crate('web'),
    'crates/web/src/glue.js': 'export {};\n',
  };

  it('gates each member with the Rust preset, whatever else its folder holds', () => {
    const { plan } = inspectRepository({ root: repository(files) });

    expect(
      plan?.projects.map(({ path: folder, preset, toolchainRoot }) => [
        folder,
        preset,
        toolchainRoot,
      ]),
    ).toEqual([
      ['.', 'rust', '.'],
      ['crates/py', 'rust', '.'],
      ['crates/web', 'rust', '.'],
    ]);
  });

  it('is found from inside a member with a config of its own', () => {
    const root = repository(files);

    expect(enclosingMember(path.join(root, 'crates/py'))?.member.path).toBe('crates/py');
  });
});

describe('a Cargo workspace in the listed projects', () => {
  const files = {
    'engine/Cargo.toml': VIRTUAL,
    'engine/crates/core/Cargo.toml': crate('core'),
    'engine/crates/cli/Cargo.toml': crate('cli'),
    'web/package.json': '{}',
  };

  function resolved(entry: { path: string; expand?: boolean }) {
    const root = repository(files);
    return resolveDeclaredProjects({ root, entries: [entry], files: listRepositoryFiles(root) });
  }

  it('stands for the members of a listed folder', () => {
    expect(resolved({ path: 'engine' })).toEqual(
      ['cli', 'core'].map((name) => ({
        path: `engine/crates/${name}`,
        origin: 'engine/Cargo.toml',
        workspace: 'engine',
        detectedPreset: 'rust',
      })),
    );
  });

  it('stays one project with "expand": false', () => {
    expect(resolved({ path: 'engine', expand: false }).map(({ path: folder }) => folder)).toEqual([
      'engine',
    ]);
  });

  it('is matched folder by folder by a glob', () => {
    expect(resolved({ path: 'engine/crates/*' }).map(({ path: folder }) => folder)).toEqual([
      'engine/crates/cli',
      'engine/crates/core',
    ]);
  });
});
