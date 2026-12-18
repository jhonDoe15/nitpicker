import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_RULE_IDS } from '../../../../../../shared/project-rules/hygiene-rules.mts';
import { rootListedConfigDependency } from './root-listed.mts';

const UNLISTED = PACKAGE_RULE_IDS.unlistedDependency;
const base = mkdtempSync(path.join(tmpdir(), 'root-listed-'));
let counter = 0;

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function tree(files: Readonly<Record<string, unknown>>, marker?: string): string {
  counter += 1;
  const folder = path.join(base, `tree-${String(counter)}`);
  mkdirSync(path.join(folder, 'packages/app'), { recursive: true });
  if (marker !== undefined) {
    mkdirSync(path.join(folder, marker));
  }
  for (const [name, content] of Object.entries(files)) {
    writeFileSync(
      path.join(folder, name),
      typeof content === 'string' ? content : JSON.stringify(content),
    );
  }
  return path.join(folder, 'packages/app');
}

const ROOT_MANIFEST = {
  name: 'repo',
  workspaces: ['packages/*'],
  devDependencies: { 'eslint-plugin-react': '7.0.0' },
  peerDependencies: { vite: '6.0.0' },
};

function finding(overrides: Readonly<Record<string, string>> = {}) {
  return {
    rule: UNLISTED,
    path: 'eslint.config.mjs',
    symbol: 'eslint-plugin-react',
    ...overrides,
  };
}

const PLUGIN = 'eslint-plugin-react';

describe('config dependencies the workspace root lists', () => {
  it('are found in the manifest of a workspace root above the project', () => {
    const isListed = rootListedConfigDependency(tree({ 'package.json': ROOT_MANIFEST }));

    expect([
      isListed(finding()),
      isListed(finding({ symbol: 'vite' })),
      isListed(finding({ symbol: 'eslint-plugin-vue' })),
    ]).toEqual([true, true, false]);
  });

  it('are found for a pnpm workspace whose manifest has no workspaces field', () => {
    const project = tree({
      'package.json': { name: 'repo', dependencies: { 'eslint-plugin-react': '7.0.0' } },
      'pnpm-workspace.yaml': 'packages:\n  - packages/*\n',
    });

    expect(rootListedConfigDependency(project)(finding())).toBe(true);
  });

  it('are found when the intermediate folders hold no readable manifest', () => {
    const project = tree({ 'package.json': ROOT_MANIFEST, 'packages/package.json': '{' });

    expect(rootListedConfigDependency(project)(finding())).toBe(true);
  });

  it('are ignored when a manifest above the project is no workspace root', () => {
    const project = tree(
      { 'package.json': { name: 'repo', devDependencies: ROOT_MANIFEST } },
      '.git',
    );

    expect(rootListedConfigDependency(project)(finding())).toBe(false);
  });

  it('are ignored above the repository the project lives in', () => {
    const project = tree({ 'package.json': ROOT_MANIFEST }, 'packages/.git');

    expect(rootListedConfigDependency(project)(finding())).toBe(false);
  });

  it.each([
    ['another rule', { rule: 'unused-dependency', path: 'eslint.config.mjs', symbol: PLUGIN }],
    ['a file that is no tool config', { rule: UNLISTED, path: 'src/index.ts', symbol: PLUGIN }],
    ['a finding without a symbol', { rule: UNLISTED, path: 'eslint.config.mjs' }],
  ])('are not looked up for %s', (_, other) => {
    const isListed = rootListedConfigDependency(tree({ 'package.json': ROOT_MANIFEST }));

    expect(isListed(other)).toBe(false);
  });
});
