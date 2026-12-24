import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { readLayeredConfig } from './read-layered.mts';
import { inheritedLayers } from './inherited.mts';
import type { FileMap } from '../../diff/git/test-support/fixture-files.mts';
import type { NitpickerConfig, ProjectOverlay } from '../../../shared/values/config-types.mts';

const git = useGitFixtures();

function repository(files: FileMap): string {
  return git.createGitRepository(files, { prefix: 'nitpicker-inherited-' }).root;
}

function member(
  root: string,
  folder = 'packages/a',
  overlay: ProjectOverlay = {},
): NitpickerConfig {
  return readLayeredConfig(path.join(root, folder), {
    overlay: { inherits: path.relative(folder, '.').split(path.sep).join('/'), ...overlay },
  });
}

describe('the root config of a monorepo as the base layer of each member', () => {
  it('gives a member the root settings, with root paths rebased onto the member', () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({
        exclude: ['packages/a/src/**', 'packages/b/**', '**/generated/**'],
        disable: ['knip'],
        thresholds: { fileLines: 400 },
        exceptions: [
          { rule: 'file-lines-limit', paths: ['packages/*/src/big.ts'], reason: 'tables' },
          { rule: 'file-lines-limit', paths: ['packages/b/x.ts'], reason: 'other member' },
        ],
        layout: { entryPoints: ['packages/a/scripts/**'], sourceRoots: ['packages/a/lib'] },
        customRules: ['packages/a/rules', 'packages/b/rules'],
      }),
      'packages/a/src/a.ts': '',
    });

    expect(member(root)).toEqual({
      exclude: ['src/**', '**/generated/**'],
      disable: ['knip'],
      thresholds: { fileLines: 400 },
      exceptions: [{ rule: 'file-lines-limit', paths: ['src/big.ts'], reason: 'tables' }],
      layout: { entryPoints: ['scripts/**'], sourceRoots: ['lib'] },
      customRules: ['rules'],
    });
  });

  it('keeps root paths anchored: a pattern naming the member or a parent folder matches nothing in it', () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({
        exclude: ['packages/a', 'packages', 'packages/a/**', '{packages/a,libs/b}/src/gen/**'],
        exceptions: [
          { rule: 'file-lines-limit', paths: ['packages/a'], reason: 'exact folder' },
          { rule: 'file-lines-limit', paths: ['{libs/b,packages/a}/big.ts'], reason: 'braces' },
        ],
        testConsole: {
          allow: [
            { contains: 'deprecated api', paths: ['packages/a/test/**'], reason: 'old sdk' },
            { contains: 'other member', paths: ['packages/b/test/**'], reason: 'old sdk' },
          ],
        },
        analyzers: [{ name: 'lint-docs', command: 'node', args: ['scripts/lint-docs.mjs'] }],
      }),
      'packages/a/src/a.ts': '',
    });

    expect(member(root)).toEqual({
      exclude: ['**', 'src/gen/**'],
      exceptions: [{ rule: 'file-lines-limit', paths: ['big.ts'], reason: 'braces' }],
      testConsole: {
        allow: [{ contains: 'deprecated api', paths: ['test/**'], reason: 'old sdk' }],
      },
    });
  });

  it('lets the member config override the root one key by key and does not inherit projects', () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({
        projects: ['packages/a'],
        exclude: ['**/legacy/**'],
        thresholds: { fileLines: 400, folderFiles: 9 },
      }),
      'packages/a/nitpicker.config.json': JSON.stringify({
        exclude: ['vendor/**'],
        thresholds: { fileLines: 250 },
      }),
    });

    expect(member(root)).toEqual({
      exclude: ['vendor/**'],
      thresholds: { fileLines: 250, folderFiles: 9 },
    });
  });

  it('names the root config when an inherited setting is invalid', () => {
    const root = repository({
      'nitpicker.config.json': '{"thresholds":{"fileLines":"long"}}',
      'packages/a/src/a.ts': '',
    });

    expect(() => member(root)).toThrow('../../nitpicker.config.json');
  });

  it('drops only the settings of another language when the root sets no preset', () => {
    const root = repository({
      'nitpicker.config.json': JSON.stringify({
        exclude: ['api/gen/**'],
        thresholds: { fileLines: 400 },
        react: { enabled: true },
      }),
      'package.json': '{"workspaces":["web"]}',
      'requirements.txt': 'mkdocs\n',
      'api/pyproject.toml': '[project]\nname = "api"\n',
    });

    expect(member(root, 'api', { preset: 'python', declared: true })).toEqual({
      preset: 'python',
      exclude: ['gen/**'],
      thresholds: { fileLines: 400 },
    });
  });

  it('inherits nothing into a member of another language than the preset the root declares', () => {
    const root = repository({
      'nitpicker.config.json': '{"preset":"typescript","exclude":["api/gen/**"]}',
      'api/pyproject.toml': '[project]\nname = "api"\n',
    });

    expect(member(root, 'api', { preset: 'python', declared: true })).toEqual({ preset: 'python' });
  });

  it('passes the root preset to a member that sets none', () => {
    const root = repository({
      'nitpicker.config.json': '{"preset":"javascript"}',
      'packages/a/index.js': '',
    });

    expect(member(root)).toEqual({ preset: 'javascript' });
  });
});

describe('root configs a member does not inherit whole', () => {
  it('leaves a root config that is not an object as it is', () => {
    const root = repository({ 'nitpicker.config.json': '[]', 'packages/a/a.ts': '' });

    expect(
      inheritedLayers(path.join(root, 'packages/a'), { inherits: '../..' }).layers.map(
        ({ config }) => config,
      ),
    ).toEqual([[]]);
  });

  it('labels a file the root extends by its own name', () => {
    const root = repository({
      'base.json': '{"thresholds":{"fileLines":250}}',
      'nitpicker.config.json': '{"extends":"base.json","preset":"java"}',
      'packages/a/a.ts': '',
    });
    const { layers, preset } = inheritedLayers(path.join(root, 'packages/a'), {
      inherits: '../..',
      memberPreset: 'java',
    });

    expect([preset, layers.map(({ label }) => label)]).toEqual([
      'java',
      ['base.json', '../../nitpicker.config.json'],
    ]);
  });
});

describe('root settings only partly valid for the member preset', () => {
  const rule = { rule: 'file-lines-limit', paths: ['packages/a/x'], reason: 'r' };
  const react = { rule: 'react-hooks/rules-of-hooks', paths: ['packages/a/x'], reason: 'r' };

  function configFor(settings: object) {
    const root = repository({
      'nitpicker.config.json': JSON.stringify(settings),
      'packages/a/a.py': '',
    });
    return inheritedLayers(path.join(root, 'packages/a'), {
      inherits: '../..',
      memberPreset: 'python',
    }).layers.map(({ config }) => config);
  }

  it('keeps the list entries and table keys the preset knows', () => {
    const precedence = ['project'];

    expect(
      configFor({
        exceptions: [rule, react],
        tools: { jscpd: { precedence }, knip: { precedence } },
      }),
    ).toEqual([{ exceptions: [{ ...rule, paths: ['x'] }], tools: { jscpd: { precedence } } }]);
  });

  it('drops a list or table of which nothing is left', () => {
    expect(
      configFor({ exceptions: [react], tools: { knip: { precedence: ['project'] } } }),
    ).toEqual([{}]);
  });
});
