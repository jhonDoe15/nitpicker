import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { createToolContext } from '../../test-support/typed/tool-context.mts';
import type { ToolContext } from '../../test-support/typed/tool-context.mts';
import type { ToolSettings } from '../../typed/context/tool-context-types.mts';
import { ignoredMutmutKeys, readMutmutConfig, writeMutmutConfig } from './mutmut-config.mts';
import { section, TEST_PATTERNS } from '../../mutation/test-support/mutmut-section.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';

function configurationContext(
  files: Readonly<Record<string, string>> = {},
  overrides: { readonly settings?: ToolSettings; readonly exclude?: readonly string[] } = {},
): ToolContext {
  const projectRoot = temporaryRoot();
  writeFiles(projectRoot, files);
  return createToolContext({
    projectRoot,
    liveRoot: projectRoot,
    settings: { sourceRoots: ['src'] },
    exclude: [],
    ...overrides,
  });
}

const read = (root: string, file: string) => readFileSync(path.join(root, file), 'utf8');

const failure = (message: string) => new Error(message);
const ensureMutmutConfiguration = (context: ToolContext) => {
  writeMutmutConfig({ context, fail: failure });
};
const LISTED = { mutmut: ['project', 'nitpicker'] };
const { createGitRepository, temporaryRoot: scratchRoot } = useGitFixtures();

function temporaryRoot(): string {
  return scratchRoot('nitpicker-mutmut-config-');
}

describe('the mutmut configuration', () => {
  it('adds the source roots and the test patterns when the project has no mutmut configuration', () => {
    const context = configurationContext({ 'pyproject.toml': '[project]\nname = "demo"\n' });

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `[project]\nname = "demo"\n\n${section(['src'])}`,
    );
  });

  it('keeps mutmut away from the Django test module names in a Django project', () => {
    const context = configurationContext({ 'manage.py': '' });

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `\n${section(
        ['src'],
        [
          ...TEST_PATTERNS,
          'tests.py',
          '*/tests.py',
          'tests_*.py',
          '*/tests_*.py',
          '*_tests.py',
          '*/*_tests.py',
        ],
      )}`,
    );
  });

  it('creates pyproject.toml when the project has none', () => {
    const context = configurationContext({}, { settings: { sourceRoots: ['pkg', 'lib'] } });

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(`\n${section(['pkg', 'lib'])}`);
  });

  it('keeps mutmut away from the excluded paths, the files and the directories below them', () => {
    const context = configurationContext(
      {},
      { exclude: ['legacy/**', 'src/demo/old.py', 'vendor/'] },
    );

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `\n${section(
        ['src'],
        [
          ...TEST_PATTERNS,
          'legacy/**',
          'legacy/**/*',
          'src/demo/old.py',
          'src/demo/old.py/*',
          'vendor/',
          'vendor/*',
        ],
      )}`,
    );
  });

  it('replaces the [tool.mutmut] table of the project, keeping only what the run needs', () => {
    const own = [
      '[project]',
      'name = "demo"',
      '',
      '[tool.mutmut]',
      'source_paths = ["app"]',
      'do_not_mutate = ["src/*"]',
      'only_mutate = ["src/a.py"]',
      'also_copy = ["data/"]',
      'process_isolation = "forkserver"',
      'max_stack_depth = 3',
      'mutate_only_covered_lines = true',
      '',
      '[tool.ruff]',
      'line-length = 100',
      '',
    ].join('\n');
    const context = configurationContext({ 'pyproject.toml': own });

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      [
        '[project]',
        'name = "demo"',
        '',
        '[tool.ruff]',
        'line-length = 100',
        '',
        section(['src']).trimEnd(),
        'also_copy = [ "data/" ]',
        'process_isolation = "forkserver"',
        '',
      ].join('\n'),
    );
  });

  it('takes also_copy from the setup.cfg section and puts nitpicker section in pyproject.toml', () => {
    const context = configurationContext({
      'setup.cfg':
        '[mutmut]\nsource_paths=app\nalso_copy=\n  data/\n  fixtures/\ndo_not_mutate=src/*\n',
    });

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `\n${section(['src']).trimEnd()}\nalso_copy = [ "data/", "fixtures/" ]\n`,
    );
  });

  it('asks for the directories to mutate when neither nitpicker nor the project names them', () => {
    const context = configurationContext({}, { settings: { sourceRoots: ['.'] } });

    expect(() => {
      ensureMutmutConfiguration(context);
    }).toThrow(
      /set "python.sourceRoots" in nitpicker.config.json or source_paths in \[tool.mutmut\]/,
    );
  });

  it('takes the source paths from the project when the source roots are the whole project', () => {
    const context = configurationContext(
      { 'pyproject.toml': '[tool.mutmut]\npaths_to_mutate = ["app"]\ndo_not_mutate = ["app/*"]\n' },
      { settings: { sourceRoots: ['.'] } },
    );

    ensureMutmutConfiguration(context);

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(`\n${section(['app'])}`);
  });
});

describe('the mutmut configuration with tools.mutmut listing the project', () => {
  const policy = (context: ToolContext) => ({
    toolPrecedence: LISTED,
    policyRoot: context.projectRoot,
  });

  it('lets the project override the keys it sets and keeps the test patterns', () => {
    const own = [
      '[tool.mutmut]',
      'source_paths = ["app"]',
      'do_not_mutate = ["app/generated/*"]',
      'mutate_only_covered_lines = true',
      'timeout_multiplier = 3',
      '',
    ].join('\n');
    const context = configurationContext({ 'pyproject.toml': own }, { exclude: ['legacy/**'] });

    ensureMutmutConfiguration({ ...context, ...policy(context) });

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `\n${section(['app'], [...TEST_PATTERNS, 'legacy/**', 'legacy/**/*', 'app/generated/*']).trimEnd()}\nmutate_only_covered_lines = true\ntimeout_multiplier = 3\n`,
    );
  });

  it('reads the setup.cfg section with typed values', () => {
    const context = configurationContext({
      'setup.cfg': '[mutmut]\nmutate_only_covered_lines=true\ntimeout_multiplier=2.5\n',
    });

    ensureMutmutConfiguration({ ...context, ...policy(context) });

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `\n${section(['src']).trimEnd()}\nmutate_only_covered_lines = true\ntimeout_multiplier = 2.5\n`,
    );
  });

  it('keeps the isolated configuration when nitpicker is listed first', () => {
    const context = configurationContext({
      'pyproject.toml': '[tool.mutmut]\nonly_mutate = ["src/a.py"]\nalso_copy = ["data/"]\n',
    });

    ensureMutmutConfiguration({
      ...context,
      toolPrecedence: { mutmut: ['nitpicker', 'project'] },
      policyRoot: context.projectRoot,
    });

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `\n${section(['src']).trimEnd()}\nalso_copy = [ "data/" ]\n`,
    );
  });

  it('reads the config of the head and writes it into the snapshot', () => {
    const head = temporaryRoot();
    writeFiles(head, {
      'pyproject.toml': '[tool.mutmut]\nsource_paths = ["app"]\nmutate_only_covered_lines = true\n',
    });
    const context = configurationContext({ 'pyproject.toml': '[project]\nname = "base"\n' });

    ensureMutmutConfiguration({ ...context, toolPrecedence: LISTED, policyRoot: head });

    expect(read(context.projectRoot, 'pyproject.toml')).toBe(
      `[project]\nname = "base"\n\n${section(['app']).trimEnd()}\nmutate_only_covered_lines = true\n`,
    );
  });

  it('names a pyproject.toml it cannot parse, with or without the opt-in', () => {
    const broken = { 'pyproject.toml': '[tool.mutmut\nsource_paths = 1\n' };
    const context = configurationContext(broken);

    expect(() => {
      ensureMutmutConfiguration(context);
    }).toThrow(/^pyproject\.toml could not be parsed \([\s\S]+\): fix it$/u);
    expect(() => {
      ensureMutmutConfiguration({ ...context, ...policy(context) });
    }).toThrow(/^pyproject\.toml could not be parsed \([\s\S]+\): fix it$/u);
  });

  it('names the pyproject.toml of a Django snapshot it cannot parse', () => {
    const head = temporaryRoot();
    writeFiles(head, { 'pyproject.toml': '[tool.mutmut]\n' });
    const context = configurationContext({ 'manage.py': '', 'pyproject.toml': '[tool.mutmut\n' });

    expect(() => {
      ensureMutmutConfiguration({ ...context, toolPrecedence: LISTED, policyRoot: head });
    }).toThrow(/^pyproject\.toml could not be parsed \([\s\S]+\): fix it$/u);
  });

  it('names the missing config', () => {
    const context = configurationContext({});

    expect(() => {
      ensureMutmutConfiguration({ ...context, ...policy(context) });
    }).toThrow(/^"tools\.mutmut\.precedence" lists "project" but a mutmut config .+ is missing/u);
  });

  it('keeps mutmut away from every Python file outside the paths of a scoped run', () => {
    const { root } = createGitRepository({
      'src/shop/orders/models.py': '',
      'src/shop/billing/bill.py': '',
      'src/shop/app.py': '',
      'scripts/tool.py': '',
    });
    const context = createToolContext({
      projectRoot: root,
      liveRoot: root,
      settings: { sourceRoots: ['src'] },
      mutationScope: ['src/shop/orders'],
    });

    ensureMutmutConfiguration(context);

    expect(read(root, 'pyproject.toml')).toBe(
      `\n${section(['src'], [...TEST_PATTERNS, 'scripts/*', 'src/shop/app.py', 'src/shop/billing/*'])}`,
    );
  });
});

describe('the mutmut table of a project', () => {
  it('keeps a setup.cfg value that is neither a list, a flag nor a number as text', () => {
    const root = temporaryRoot();
    writeFiles(root, {
      'setup.cfg': '[mutmut]\nprocess_isolation = forkserver\ndebug = T\nsource_paths = app\n',
    });

    expect(readMutmutConfig(root)).toEqual({
      file: 'setup.cfg',
      table: { process_isolation: 'forkserver', debug: true, source_paths: ['app'] },
    });
  });

  it('names the checked pyproject.toml that does not parse beside a valid policy root', () => {
    const policyRoot = temporaryRoot();
    writeFiles(policyRoot, { 'pyproject.toml': '[tool.mutmut]\nsource_paths = ["src"]\n' });
    const context = configurationContext({ 'pyproject.toml': '[tool.mutmut\n' });

    expect(() => {
      ensureMutmutConfiguration({
        ...context,
        policyRoot,
        toolPrecedence: { mutmut: ['project'] },
      });
    }).toThrow(/^pyproject\.toml could not be parsed \(Invalid TOML document[\s\S]+\): fix it$/u);
  });

  it('fails on a policy root config that does not parse beside a valid checked one', () => {
    const policyRoot = temporaryRoot();
    writeFiles(policyRoot, { 'pyproject.toml': '[tool.mutmut\n' });
    const context = configurationContext({ 'pyproject.toml': '[project]\nname = "demo"\n' });

    expect(() => {
      ensureMutmutConfiguration({
        ...context,
        policyRoot,
        toolPrecedence: { mutmut: ['project'] },
      });
    }).toThrow(/^pyproject\.toml could not be parsed \(Invalid TOML document[\s\S]+\): fix it$/u);
  });

  it('names the keys nitpicker does not carry over', () => {
    expect(
      ignoredMutmutKeys({ also_copy: [], source_paths: [], paths_to_mutate: [], debug: true }),
    ).toEqual(['debug']);
  });
});
