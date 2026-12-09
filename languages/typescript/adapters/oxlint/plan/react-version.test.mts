import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { reactSettings } from './react-version.mts';

const RULE = 'react-x/no-leaked-conditional-rendering';
const SETTING = `${RULE}.strings-allowed`;
const chosen = new Set([RULE]);
const roots: string[] = [];

afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function group(version?: unknown) {
  return {
    files: ['src/a.tsx'],
    rules: { [RULE]: 'error' },
    globals: {},
    settings: version === undefined ? {} : { 'react-x': { version } },
  };
}

function projectWithReact(version: unknown): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-react-version-'));
  roots.push(root);
  const react = path.join(root, 'node_modules', 'react');
  mkdirSync(react, { recursive: true });
  writeFileSync(
    path.join(react, 'package.json'),
    JSON.stringify({ name: 'react', main: 'index.js' }),
  );
  writeFileSync(
    path.join(react, 'index.js'),
    `module.exports = { version: ${JSON.stringify(version)} };`,
  );
  return root;
}

describe('the React version the leaked-rendering rule reads', () => {
  it.each([
    ['17.0.2', false],
    ['17.x', false],
    ['^17.0.0', false],
    ['>=16', false],
    ['v17.0.0', false],
    ['17.0.0+build', false],
    ['18.x', true],
    ['18.0.0.1', true],
    ['18.0.0-rc.1', false],
    ['18', true],
    ['18.0.0', true],
    ['19.2.0', true],
    ['latest', true],
  ])('lets strings render from React 18 on (%s)', (version, allowed) => {
    expect(reactSettings(group(version), tmpdir(), chosen)).toEqual([
      `${SETTING}=${String(allowed)}`,
    ]);
  });

  it('detects the version from the project when the settings leave it out', () => {
    const root = projectWithReact('16.14.0');

    expect(reactSettings(group('detect'), root, chosen)).toEqual([`${SETTING}=false`]);
    expect(reactSettings(group(), root, chosen)).toEqual([`${SETTING}=false`]);
  });

  it('falls back to a current React when the installed one reports no version', () => {
    expect(reactSettings(group(), projectWithReact(undefined), chosen)).toEqual([
      `${SETTING}=true`,
    ]);
  });

  it('falls back to a current React when the project has none', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-react-missing-'));
    roots.push(root);

    expect(reactSettings(group(), root, chosen)).toEqual([`${SETTING}=true`]);
  });

  it('adds nothing when the rule does not run on the engine', () => {
    expect(reactSettings(group('17.0.2'), tmpdir(), new Set())).toEqual([]);
  });
});
