import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { copyGitTemplate, createGitTemplate } from '../../diff/git/test-support/git-repository.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import { resolveProjectRoot } from './project-root.mts';

const temporaryRoots: string[] = [];
afterEach(() => {
  for (const root of temporaryRoots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('project root resolution', () => {
  let gitTemplateRoot: string;

  beforeAll(() => {
    gitTemplateRoot = createGitTemplate();
  });

  it('finds a uv workspace declared in either form of its pyproject.toml', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-project-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(path.join(root, 'package.json'), '{}');
    const declarations = {
      table: '[tool.uv.workspace]\nmembers = ["libs/*"]\n',
      inline: '[tool.uv]\nworkspace = { members = ["libs/*"] }\n',
      none: '[tool.uv]\npackage = false\n',
    };
    for (const [form, text] of Object.entries(declarations)) {
      mkdirSync(path.join(root, form, 'libs/a/src'), { recursive: true });
      writeFileSync(path.join(root, form, 'pyproject.toml'), text);
    }
    expect(
      Object.keys(declarations).map((form) =>
        resolveProjectRoot(path.join(root, form, 'libs/a/src')),
      ),
    ).toEqual([path.join(root, 'table'), path.join(root, 'inline'), root]);
  });

  it('finds a Cargo workspace from its root or a member when no nearer primary root exists', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-cargo-root-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(path.join(root, 'Cargo.toml'), '[workspace]\nmembers = ["crates/*"]\n');
    mkdirSync(path.join(root, 'crates/core/src'), { recursive: true });
    writeFileSync(
      path.join(root, 'crates/core/Cargo.toml'),
      '[package]\nname = "core"\nworkspace = "../.."\n',
    );
    expect(resolveProjectRoot(root)).toBe(root);
    expect(resolveProjectRoot(path.join(root, 'crates/core/src'))).toBe(root);
  });

  it('finds a Cargo workspace with path dependencies even without a members list', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-cargo-pathdep-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(
      path.join(root, 'Cargo.toml'),
      '[package]\nname = "app"\n[dependencies]\nhelper = { path = "crates/helper" }\n[workspace]\n',
    );
    mkdirSync(path.join(root, 'crates/helper/src'), { recursive: true });
    writeFileSync(path.join(root, 'crates/helper/Cargo.toml'), '[package]\nname = "helper"\n');
    expect(resolveProjectRoot(root)).toBe(root);
    expect(resolveProjectRoot(path.join(root, 'crates/helper/src'))).toBe(root);

    writeFileSync(
      path.join(root, 'Cargo.toml'),
      '[package]\nname = "app"\n[dependencies]\nhelper = { path = "crates/helper" }\n[workspace]\nexclude = ["crates"]\n',
    );
    expect(() => resolveProjectRoot(root)).toThrow(/No package\.json or nitpicker\.config\.json/u);
  });

  it('skips a standalone Cargo opt-out crate with an empty workspace table', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-cargo-optout-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(path.join(root, 'Cargo.toml'), '[workspace]\nmembers = ["crates/*"]\n');
    mkdirSync(path.join(root, 'crates/core'), { recursive: true });
    writeFileSync(path.join(root, 'crates/core/Cargo.toml'), '[package]\nname = "core"\n');
    mkdirSync(path.join(root, 'examples/demo/src'), { recursive: true });
    writeFileSync(
      path.join(root, 'examples/demo/Cargo.toml'),
      '[package]\nname = "demo"\n\n[workspace]\n',
    );
    expect(resolveProjectRoot(path.join(root, 'examples/demo/src'))).toBe(root);
  });

  it.each([
    ['plain package', '[package]\nname = "solo"\n'],
    ['empty workspace', '[package]\nname = "solo"\n[workspace]\n'],
    ['root-only members', '[package]\nname = "solo"\n[workspace]\nmembers = ["."]\n'],
    [
      'workspace dependencies only',
      '[package]\nname = "solo"\n[workspace.dependencies]\nserde = "1"\n',
    ],
    ['non-table workspace', 'workspace = "not-a-table"\n'],
    ['unreadable TOML', '[workspace\n'],
  ])('ignores a Cargo.toml with %s', (_caseName, text) => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-cargo-nonws-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(path.join(root, 'Cargo.toml'), text);
    expect(() => resolveProjectRoot(root)).toThrow(
      new Error(
        `No package.json or nitpicker.config.json found in the repository root ${root}. ` +
          'The current folder has Cargo.toml: create nitpicker.config.json with {"preset": "rust"} ' +
          `(or run nitpicker init). ${linkSentence('noProjectFound')}`,
      ),
    );
  });

  it.each(['settings.gradle', 'settings.gradle.kts'])(
    'finds a Gradle composite build declared in %s from its root or an included build',
    (settings) => {
      const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-root-')));
      temporaryRoots.push(root);
      copyGitTemplate(gitTemplateRoot, root);
      writeFileSync(path.join(root, settings), 'includeBuild("services/orders")\n');
      mkdirSync(path.join(root, 'services/orders/src/main/java'), { recursive: true });
      writeFileSync(path.join(root, 'services/orders', settings), '');
      writeFileSync(
        path.join(root, 'services/orders/src/main/java/Orders.java'),
        'class Orders {}\n',
      );
      expect(resolveProjectRoot(root)).toBe(root);
      expect(resolveProjectRoot(path.join(root, 'services/orders/src/main/java'))).toBe(root);
    },
  );

  it('ignores Gradle settings whose included builds have no JVM source code', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-noncomp-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(
      path.join(root, 'settings.gradle'),
      "include(':app')\nincludeBuild('build-logic')\nincludeBuild('empty')\n",
    );
    mkdirSync(path.join(root, 'build-logic/src/main/java'), { recursive: true });
    writeFileSync(path.join(root, 'build-logic/settings.gradle'), '');
    writeFileSync(path.join(root, 'build-logic/src/main/java/Logic.java'), 'class Logic {}\n');
    mkdirSync(path.join(root, 'empty'), { recursive: true });
    writeFileSync(path.join(root, 'empty/settings.gradle'), '');
    expect(() => resolveProjectRoot(root)).toThrow(
      new Error(
        `No package.json or nitpicker.config.json found in the repository root ${root}. ` +
          'The current folder has settings.gradle: create nitpicker.config.json with {"preset": "java"} ' +
          `(or run nitpicker init). ${linkSentence('noProjectFound')}`,
      ),
    );
  });

  it('ignores a directory named settings.gradle instead of crashing', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-dir-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    mkdirSync(path.join(root, 'settings.gradle'));
    expect(() => resolveProjectRoot(root)).toThrow(/No package\.json or nitpicker\.config\.json/u);
  });

  it.each([
    ['package.json', '{}'],
    ['nitpicker.config.json', '{"preset":"typescript"}'],
    ['pyproject.toml', '[tool.uv.workspace]\nmembers = ["libs/*"]\n'],
  ])('keeps an enclosing %s ahead of a nested Cargo or Gradle workspace', (marker, content) => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-primary-wins-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(path.join(root, marker), content);
    mkdirSync(path.join(root, 'rust/crates/a/src'), { recursive: true });
    writeFileSync(path.join(root, 'rust/Cargo.toml'), '[workspace]\nmembers = ["crates/*"]\n');
    writeFileSync(path.join(root, 'rust/crates/a/Cargo.toml'), '[package]\nname = "a"\n');
    mkdirSync(path.join(root, 'jvm/services/orders/src/main/java'), { recursive: true });
    writeFileSync(path.join(root, 'jvm/settings.gradle'), "includeBuild('services/orders')\n");
    writeFileSync(path.join(root, 'jvm/services/orders/settings.gradle'), '');
    writeFileSync(
      path.join(root, 'jvm/services/orders/src/main/java/Orders.java'),
      'class Orders {}\n',
    );
    expect(resolveProjectRoot(path.join(root, 'rust/crates/a/src'))).toBe(root);
    expect(resolveProjectRoot(path.join(root, 'jvm/services/orders/src/main/java'))).toBe(root);
  });

  it('finds the nearest package or nitpicker config bounded by the git repository', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-project-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFileSync(path.join(root, 'package.json'), '{}');
    mkdirSync(path.join(root, 'packages/leaf'), { recursive: true });
    writeFileSync(path.join(root, 'packages/package.json'), '{}');
    expect(resolveProjectRoot(path.join(root, 'packages/leaf'))).toBe(path.join(root, 'packages'));
    mkdirSync(path.join(root, 'service/src'), { recursive: true });
    writeFileSync(path.join(root, 'service/nitpicker.config.json'), '{"preset":"java"}');
    expect(resolveProjectRoot(path.join(root, 'service/src'))).toBe(path.join(root, 'service'));
    const emptyRoot = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-empty-project-')));
    temporaryRoots.push(emptyRoot);
    copyGitTemplate(gitTemplateRoot, emptyRoot);
    expect(() => resolveProjectRoot(emptyRoot)).toThrow(
      new Error(
        `No package.json or nitpicker.config.json found in the repository root ${emptyRoot}. ` +
          'For a Java, Kotlin, Python or Go project, create nitpicker.config.json with its preset, for example {"preset": "java"}. ' +
          linkSentence('noProjectFound'),
      ),
    );
  });

  it.each([
    ['build.gradle', 'java'],
    ['pom.xml', 'java'],
    ['pyproject.toml', 'python'],
    ['go.mod', 'go'],
    ['Cargo.toml', 'rust'],
  ])('names the preset of a %s folder that has no config', (marker, preset) => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-unconfigured-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    mkdirSync(path.join(root, 'service'));
    writeFileSync(path.join(root, 'service', marker), '');
    const advice =
      `The current folder has ${marker}: create nitpicker.config.json with {"preset": "${preset}"} ` +
      '(or run nitpicker init).';
    expect(() => resolveProjectRoot(path.join(root, 'service'))).toThrow(
      new Error(
        `No package.json or nitpicker.config.json found between ${path.join(root, 'service')} ` +
          `and repository root ${root}. ${advice} ${linkSentence('noProjectFound')}`,
      ),
    );
    writeFileSync(path.join(root, marker), '');
    expect(() => resolveProjectRoot(root)).toThrow(
      new Error(
        `No package.json or nitpicker.config.json found in the repository root ${root}. ${advice} ` +
          linkSentence('noProjectFound'),
      ),
    );
  });
});

describe('project root outside Git', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('repeats what Git said', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-no-git-')));
    temporaryRoots.push(root);

    expect(() => resolveProjectRoot(root)).toThrow(/\ngit said:\nfatal: not a git repository/u);
  });

  it('quotes nothing when Git cannot be started', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-no-git-')));
    temporaryRoots.push(root);
    vi.stubEnv('PATH', root);

    expect(() => resolveProjectRoot(root)).toThrow(/run it inside a Git checkout\. See /u);
    expect(() => resolveProjectRoot(root)).not.toThrow(/git said/u);
  });
});
