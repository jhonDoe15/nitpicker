import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import {
  resolveHeadPolicy,
  withHeadCheckoutFacts,
} from '../../test-runners/typed/head-policy-views.mts';
import { withHeadPolicyFileAsync } from '../../../../../shared/head-policy.mts';
import { runDeadCode } from '../runners/repository.mts';
import { testOptions } from '../../test-runners/test-support/test-options.mts';
import type { Finding } from '../../static-checks/shared.mts';
import type { HeadPolicyFile } from '../../../preset/typed/head-policy-types.mts';
import { fieldAt } from '../../../../../scripts/json/fields.mts';

const roots: string[] = [];
afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

const MANIFEST = { name: 'app', private: true, type: 'module' };
const SOURCES = {
  'src/main.ts': "import { used } from './used';\nconsole.log(used);\n",
  'src/used.ts': 'export const used = 1;\nexport const extra = 2;\n',
  'src/unused.ts': 'export const unused = 3;\n',
  'src/plugin.ts': 'export default 4;\n',
  'src/legacy/old.ts': 'export const old = 5;\n',
  'src/generated/gen.ts': 'export const gen = 6;\n',
  'lib/stray.ts': 'export const stray = 7;\n',
};
const PROJECT_KNIP = {
  entry: ['src/plugin.ts', '!src/main.ts'],
  project: ['lib/**/*.ts', '!src/generated/**'],
  ignore: ['src/legacy/**'],
  rules: { exports: 'off' },
  treatConfigHintsAsErrors: true,
};

function createProject(
  files: Readonly<Record<string, unknown>>,
  manifest: object = MANIFEST,
): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-knip-precedence-'));
  roots.push(root);
  symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(root, 'node_modules'));
  for (const [name, text] of Object.entries({ 'package.json': manifest, ...files })) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), typeof text === 'string' ? text : JSON.stringify(text));
  }
  return root;
}

function deadCode(root: string, policy: HeadPolicyFile): Promise<Finding[]> {
  return withHeadPolicyFileAsync(policy, (policyFile) => {
    vi.stubEnv(HEAD_POLICY_ENV, policyFile);
    return runDeadCode(
      testOptions({
        projectRoot: root,
        policyRoot: PACKAGE_ROOT,
        liveProjectRoot: PACKAGE_ROOT,
        analyzerName: 'dead-code',
        kind: 'dead-code',
        environment: process.env,
      }),
    );
  });
}

function reported(findings: readonly Finding[]): string[] {
  return findings
    .filter(({ rule }) => ['files', 'exports', 'unused-dependency'].includes(rule))
    .map(({ rule, path: file, symbol }) => (rule === 'files' ? file : `${rule} ${String(symbol)}`))
    .toSorted();
}

function knipConfig(precedence: string[], preset?: string): Readonly<Record<string, unknown>> {
  return { ...(preset === undefined ? {} : { preset }), tools: { knip: { precedence } } };
}

const NITPICKER_ONLY = [
  'exports extra',
  'src/generated/gen.ts',
  'src/legacy/old.ts',
  'src/plugin.ts',
  'src/unused.ts',
];

describe('knip project config precedence', () => {
  it.each([
    [['nitpicker'], NITPICKER_ONLY],
    [['project'], ['src/unused.ts']],
    [['project', 'nitpicker'], ['src/unused.ts']],
    [
      ['nitpicker', 'project'],
      ['exports extra', 'src/unused.ts'],
    ],
  ])('runs the pinned knip with %j', async (precedence, expected) => {
    const root = createProject({ ...SOURCES, 'knip.json': JSON.stringify(PROJECT_KNIP) });
    const policy = resolveHeadPolicy(knipConfig(precedence), root);
    expect(reported(await deadCode(root, policy))).toEqual(expected);
  });

  it('reads the report when a config file knip loads prints to stdout', async () => {
    const manifest = { ...MANIFEST, devDependencies: { '@playwright/test': '1.0.0' } };
    const config =
      "console.log('[dotenv@17.2.2] injecting env (0) from .env');\nexport default {};\n";
    const root = createProject({ ...SOURCES, 'playwright.config.ts': config }, manifest);
    expect(reported(await deadCode(root, resolveHeadPolicy({}, root)))).toEqual([
      ...NITPICKER_ONLY,
      'unused-dependency @playwright/test',
    ]);
  });

  it('lays the project config over the JavaScript preset', async () => {
    const sources = Object.fromEntries(
      Object.entries(SOURCES).map(([name, text]) => [name.replace(/\.ts$/u, '.js'), text]),
    );
    const config = { ...PROJECT_KNIP, entry: ['src/plugin.js'], project: ['!src/generated/**'] };
    const root = createProject({ ...sources, 'knip.json': JSON.stringify(config) });
    async function javascript(precedence: string[]): Promise<string[]> {
      return reported(
        await deadCode(root, resolveHeadPolicy(knipConfig(precedence, 'javascript'), root)),
      );
    }
    expect(await javascript(['nitpicker'])).toEqual(
      NITPICKER_ONLY.map((file) => file.replace(/\.ts$/u, '.js')),
    );
    expect(await javascript(['project', 'nitpicker'])).toEqual(['src/unused.js']);
  });

  it('never applies the knip key in package.json without the opt-in (guard canary for knip bumps)', async () => {
    const manifest = { ...MANIFEST, knip: { rules: { files: 'off', exports: 'off' } } };
    const root = createProject(SOURCES, manifest);
    expect(reported(await deadCode(root, resolveHeadPolicy({}, root)))).toEqual([
      ...NITPICKER_ONLY,
    ]);
    const optedIn = resolveHeadPolicy(knipConfig(['project', 'nitpicker']), root);
    expect(fieldAt(optedIn, 'tools', 'knip', 'projectConfig')).toEqual(manifest.knip);
    expect(reported(await deadCode(root, optedIn))).toEqual([]);
  });

  it('loads a TypeScript config with regular expressions from the head checkout', async () => {
    const manifest = { ...MANIFEST, dependencies: { 'left-pad': '1.3.0' } };
    const config = [
      "import type { KnipConfig } from 'knip';",
      "const config: KnipConfig = { ignoreDependencies: [/^left-/u], entry: ['src/plugin.ts'] };",
      'export default async () => config;',
      '',
    ].join('\n');
    const root = createProject({ ...SOURCES, 'knip.ts': config }, manifest);
    const policy = resolveHeadPolicy(knipConfig(['nitpicker', 'project']), root);
    expect(fieldAt(policy, 'tools', 'knip', 'projectConfig', 'ignoreDependencies')).toEqual([
      { $nitpickerRegExp: ['^left-', 'u'] },
    ]);
    expect(reported(await deadCode(root, policy))).toEqual(
      NITPICKER_ONLY.filter((item) => item !== 'src/plugin.ts'),
    );
    expect(reported(await deadCode(root, resolveHeadPolicy({}, root)))).toEqual(
      [...NITPICKER_ONLY, 'unused-dependency left-pad'].toSorted(),
    );
  });

  it('carries the per-workspace configs and keeps nitpicker on the root workspace', async () => {
    const manifest = { ...MANIFEST, workspaces: ['packages/*'] };
    const workspaceKnip = {
      workspaces: {
        '.': { ignore: ['src/legacy/**'] },
        'packages/lib': { entry: ['src/index.ts', 'src/tool.ts'] },
      },
    };
    const root = createProject(
      {
        ...SOURCES,
        'packages/lib/package.json': JSON.stringify({ name: 'lib', main: 'src/index.ts' }),
        'packages/lib/src/index.ts': 'export const lib = 1;\n',
        'packages/lib/src/tool.ts': 'export const tool = 2;\n',
        'knip.json': JSON.stringify(workspaceKnip),
      },
      manifest,
    );
    async function files(precedence: string[]): Promise<string[]> {
      return reported(await deadCode(root, resolveHeadPolicy(knipConfig(precedence), root))).filter(
        (entry) => !entry.startsWith('exports '),
      );
    }
    expect(await files(['nitpicker'])).toEqual([
      'packages/lib/src/tool.ts',
      'src/generated/gen.ts',
      'src/legacy/old.ts',
      'src/plugin.ts',
      'src/unused.ts',
    ]);
    expect(await files(['project', 'nitpicker'])).toEqual([
      'src/generated/gen.ts',
      'src/plugin.ts',
      'src/unused.ts',
    ]);
  });

  it('applies the head config to the base snapshot', async () => {
    const head = createProject({ ...SOURCES, 'knip.json': JSON.stringify(PROJECT_KNIP) });
    const base = createProject({ ...SOURCES, 'knip.json': '{}' });
    const headPolicy = resolveHeadPolicy(knipConfig(['project', 'nitpicker']), head);
    const basePolicy = withHeadCheckoutFacts(
      resolveHeadPolicy(knipConfig(['project', 'nitpicker']), undefined),
      headPolicy,
    );
    expect(fieldAt(basePolicy, 'tools', 'knip')).toEqual(fieldAt(headPolicy, 'tools', 'knip'));
    expect(reported(await deadCode(base, basePolicy))).toEqual(['src/unused.ts']);
    const notOptedIn = withHeadCheckoutFacts(resolveHeadPolicy({}, undefined), headPolicy);
    expect(reported(await deadCode(base, notOptedIn))).toEqual([...NITPICKER_ONLY]);
  });

  it('keeps the knip key out when the project root is reached through a symlink', async () => {
    const root = createProject(SOURCES, { ...MANIFEST, knip: { ignore: ['src/**'] } });
    const linked = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-knip-link-')), 'app');
    roots.push(path.dirname(linked));
    symlinkSync(root, linked);
    expect(reported(await deadCode(linked, resolveHeadPolicy({}, linked)))).toEqual([
      ...NITPICKER_ONLY,
    ]);
  });

  it('fails the dead-code check when the opted-in config is missing or malformed', async () => {
    const root = createProject(SOURCES);
    await expect(deadCode(root, resolveHeadPolicy(knipConfig(['project']), root))).rejects.toThrow(
      '"tools.knip.precedence" lists "project" but a knip config (knip.json',
    );
    writeFileSync(path.join(root, 'knip.json'), '{ "entry": [');
    await expect(deadCode(root, resolveHeadPolicy(knipConfig(['project']), root))).rejects.toThrow(
      "Could not read the project's knip config (knip.json)",
    );
  });

  it('never reads the temporary config files other analyzers write into the package root', async () => {
    const temporary = "import './src/unused.ts';\nexport default {};\n";
    const config = { entry: ['*.config.mjs'] };
    const root = createProject({
      ...SOURCES,
      'knip.json': JSON.stringify(config),
      '.nitpicker-diff-dependency-cruiser-1-a.config.mjs': temporary,
    });
    const policy = resolveHeadPolicy(knipConfig(['nitpicker', 'project']), root);
    expect(reported(await deadCode(root, policy))).toEqual([
      'exports extra',
      'src/generated/gen.ts',
      'src/legacy/old.ts',
      'src/plugin.ts',
      'src/unused.ts',
    ]);
  });
});
