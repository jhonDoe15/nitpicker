import { textOf } from '../../../../shared/values/readers.mts';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, onTestFinished, vi } from 'vitest';
import { spawnInvocation } from '../../../../core/fix/run-fix.mts';
import type { FixInvocation } from '../../../../core/fix/typed/fix-types.mts';
import { linkSentence } from '../../../../shared/messages/test-support/link-sentence.mts';
import { resolveHeadPolicy, resolveLayoutFor } from '../test-support/fix-test-support.mts';
import { directWriter } from '../../../../core/fix/engine/writer.mts';
import project from './fixtures/project.json' with { type: 'json' };
import { knipArguments, knipFixStep, type KnipFixSettings } from './knip-fix-step.mts';
import { knipFixTypes } from './knip-fix-types.mts';
import { tempProjects } from '../../preset/eslint-config/test-support/temp-projects.mts';
import { DEFAULT_PRESET, loadLanguages } from '../../../../core/languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET]);

const projectWith = tempProjects('nitpicker-knip-fix-test-');

function createProject(): string {
  return projectWith(project);
}

function settingsFor(root: string, overrides: Partial<KnipFixSettings>): KnipFixSettings {
  const policy = resolveHeadPolicy();
  return {
    repositoryRoot: root,
    projectRoot: root,
    baseRef: 'base',
    scope: undefined,
    allFiles: false,
    dryRun: false,
    config: undefined,
    headPolicy: undefined,
    selectedRules: [],
    executeFixCommand: () => undefined,
    recipes: undefined,
    writer: directWriter(root),
    layout: resolveLayoutFor(policy),
    knipSettings: policy.tools?.['knip'],
    policyEnvironment: {},
    ...overrides,
  };
}

function fix(
  root: string,
  names: readonly string[],
  selectedRules: readonly string[] = [],
  execute: (invocation: FixInvocation) => unknown = (invocation) =>
    spawnInvocation(invocation, undefined),
) {
  return knipFixStep(
    settingsFor(root, { executeFixCommand: (invocation) => execute(invocation), selectedRules }),
    names.map((name) => ({ path: name })),
  );
}

function read(root: string, name: string): string {
  return readFileSync(path.join(root, name), 'utf8');
}

describe('knipFixTypes', () => {
  it('fixes only dependencies by default, because a dropped export leaves an unused declaration', () => {
    expect(knipFixTypes([])).toEqual(['dependencies']);
  });

  it('maps each selected dead-code rule to its knip fix type', () => {
    expect(knipFixTypes(['dead-code/files', 'dead-code/types', 'eslint-lint/no-empty'])).toEqual([
      'types',
      'files',
    ]);
    expect(knipFixTypes(['dead-code/unused-dependency'])).toEqual(['dependencies']);
    expect(knipFixTypes(['eslint-lint/no-empty'])).toEqual([]);
  });
});

describe('knipFixStep', () => {
  it('drops unused exports and types only when their rules are selected', () => {
    const root = createProject();
    expect(fix(root, ['src/lib.ts'])).toEqual({ toolErrors: [], notes: [] });
    expect(read(root, 'src/lib.ts')).toBe(project['src/lib.ts']);

    const result = fix(root, ['src/lib.ts'], ['dead-code/exports', 'dead-code/types']);

    expect(result).toEqual({ toolErrors: [], notes: ['knip --fix rewrote src/lib.ts'] });
    expect(read(root, 'src/lib.ts')).toBe(
      'export function used(): number {\n  return 1;\n}\nfunction spare(): number {\n  return 2;\n}\ntype Spare = { a: number };\n',
    );
    expect(read(root, 'package.json')).toBe(project['package.json']);
    expect(existsSync(path.join(root, 'src/orphan.ts'))).toBe(true);
    expect(readdirNames(root)).toEqual(['package.json', 'src', 'tsconfig.json']);
  });

  it('removes an unused dependency from a changed package.json and keeps its indentation', () => {
    const root = createProject();
    const result = fix(root, ['package.json']);

    expect(result.notes).toEqual(['knip --fix rewrote package.json']);
    expect(read(root, 'package.json')).toBe(
      '{\n    "name": "sample",\n    "type": "module",\n    "dependencies": {}\n}\n',
    );
    expect(read(root, 'src/lib.ts')).toBe(project['src/lib.ts']);
  });

  it('hands the installed packages to the copy it works on', () => {
    const root = projectWith({ ...project, 'node_modules/left-pad/package.json': '{}' });
    const installed: string[] = [];
    fix(root, ['package.json'], [], ({ cwd }) => {
      installed.push(...readdirSync(path.join(textOf(cwd), 'node_modules')));
      return { status: 0, stdout: '', stderr: '' };
    });

    expect(installed).toEqual(['left-pad']);
  });

  it('keeps a dependency that code loads by name', () => {
    const root = createProject();
    writeFileSync(
      path.join(root, 'src/main.ts'),
      "import { used } from './lib.js';\nconst PADS = { left: 'left-pad' };\nconsole.log(used(), await import(PADS[process.argv[2]]));\n",
    );

    expect(fix(root, ['package.json'])).toEqual({ toolErrors: [], notes: [] });
    expect(read(root, 'package.json')).toBe(project['package.json']);
  });

  it('keeps dependencies when the engine cannot tell which ones code loads by name', () => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');
    onTestFinished(() => {
      vi.unstubAllEnvs();
    });
    const root = createProject();

    expect(fix(root, ['package.json'])).toEqual({ toolErrors: [], notes: [] });
    expect(read(root, 'package.json')).toBe(project['package.json']);
  });

  it('keeps a dependency that the configuration excepts, and no other', () => {
    const root = createProject();
    const manifest = project['package.json'].replace(
      '"1.3.0"',
      '"1.3.0",\n        "spare": "1.0.0"',
    );
    writeFileSync(path.join(root, 'package.json'), manifest);
    const exceptions = [
      { rule: 'unused-dependency', paths: ['package.json'], packages: ['left-pad'], reason: 'r' },
      {
        rule: 'unused-dependency',
        paths: ['other/package.json'],
        packages: ['spare'],
        reason: 'r',
      },
    ];

    const result = knipFixStep(
      settingsFor(root, {
        headPolicy: { exceptions },
        executeFixCommand: (invocation) => spawnInvocation(invocation, undefined),
      }),
      [{ path: 'package.json' }],
    );

    expect(result.notes).toEqual(['knip --fix rewrote package.json']);
    expect(read(root, 'package.json')).toBe(project['package.json']);
  });

  it('reports a package.json that cannot be read', () => {
    const root = createProject();
    writeFileSync(path.join(root, 'package.json'), '{');

    const { toolErrors, notes } = fix(root, ['package.json']);

    expect(notes).toEqual([]);
    expect(toolErrors).toHaveLength(1);
    expect(read(root, 'package.json')).toBe('{');
  });

  it('keeps a package.json that has no final newline without one', () => {
    const root = createProject();
    writeFileSync(path.join(root, 'package.json'), project['package.json'].trimEnd());

    fix(root, ['package.json']);

    expect(read(root, 'package.json').endsWith('}')).toBe(true);
  });

  it('puts back the final newline that knip dropped from a package.json', () => {
    const root = createProject();
    function dropping(invocation: FixInvocation): unknown {
      const result = spawnInvocation(invocation, undefined);
      const copy = path.join(textOf(invocation.cwd), 'package.json');
      writeFileSync(copy, readFileSync(copy, 'utf8').trimEnd());
      return result;
    }

    fix(root, ['package.json'], [], dropping);

    expect(read(root, 'package.json')).toBe(
      '{\n    "name": "sample",\n    "type": "module",\n    "dependencies": {}\n}\n',
    );
  });

  it('leaves unused files alone unless dead-code/files is selected', () => {
    const root = createProject();

    expect(fix(root, ['src/orphan.ts']).notes).toEqual([]);
    expect(existsSync(path.join(root, 'src/orphan.ts'))).toBe(true);

    const deleted = fix(root, ['src/orphan.ts'], ['dead-code/files']);

    expect(deleted.notes).toEqual(['knip --fix deleted src/orphan.ts']);
    expect(existsSync(path.join(root, 'src/orphan.ts'))).toBe(false);
    expect(existsSync(path.join(root, 'src/untouched.ts'))).toBe(true);
  });

  it('does nothing when only other rules are selected', () => {
    const root = createProject();

    expect(fix(root, ['src/lib.ts'], ['eslint-lint/no-empty'])).toEqual({
      toolErrors: [],
      notes: [],
    });
    expect(read(root, 'src/lib.ts')).toBe(project['src/lib.ts']);
  });

  it('reports a knip failure as a tool error', () => {
    const root = createProject();
    const failing = knipFixStep(
      settingsFor(root, {
        executeFixCommand: () => ({ status: 2, stdout: '', stderr: 'boom' }),
        selectedRules: ['dead-code/exports'],
      }),
      [{ path: 'src/lib.ts' }],
    );

    expect(failing.toolErrors).toEqual([
      {
        tool: 'knip-fix',
        snapshot: 'fix',
        message: `knip-fix failed: boom. ${linkSentence('fixersFail')}`,
      },
    ]);
  });
});

function readdirNames(root: string): string[] {
  return readdirSync(root).toSorted();
}

describe('knipArguments', () => {
  it('fails when knip is not installed', () => {
    expect(() => knipArguments('knip.json', ['exports'], () => ({ binPath: undefined }))).toThrow(
      new Error('knip is not installed'),
    );
  });
});
