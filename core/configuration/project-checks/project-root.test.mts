import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { copyGitTemplate, createGitTemplate } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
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

  it('finds a Cargo workspace or a Gradle composite build without a config', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-project-')));
    temporaryRoots.push(root);
    copyGitTemplate(gitTemplateRoot, root);
    writeFiles(root, {
      'cargo/Cargo.toml': '[workspace]\nmembers = ["crates/*"]\n',
      'cargo/crates/a/Cargo.toml': '[package]\nname = "a"\n',
      'gradle/settings.gradle': "includeBuild 'orders'\n",
      'gradle/orders/settings.gradle': "rootProject.name = 'orders'\n",
      'gradle/orders/build.gradle': "plugins { id 'java' }\n",
      'gradle/orders/src/main/java/Order.java': 'class Order {}\n',
      'crate/Cargo.toml': '[package]\nname = "crate"\n',
    });
    expect(
      ['cargo', 'cargo/crates/a', 'gradle', 'gradle/orders'].map((folder) =>
        path.relative(root, resolveProjectRoot(path.join(root, folder))),
      ),
    ).toEqual(['cargo', 'cargo', 'gradle', 'gradle']);
    expect(() => resolveProjectRoot(path.join(root, 'crate'))).toThrow('has Cargo.toml');

    writeFileSync(path.join(root, 'package.json'), '{}');
    expect(resolveProjectRoot(path.join(root, 'cargo/crates/a'))).toBe(root);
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
