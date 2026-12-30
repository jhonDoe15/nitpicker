import { spawnSync } from 'node:child_process';
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { parseJson } from '../../../../shared/values/readers.mts';

const LANGUAGE_ROOT = path.resolve(import.meta.dirname, '../..');
const IMPORTER = path.join(import.meta.dirname, 'test-support/import-modules.mts');
const UNSHIPPED_FOLDERS = new Set(['node_modules', 'fixtures', 'test-support', '__tests__']);
const TOOL_CONFIG = /\.config\.mts$/u;
const TEST_SUPPORT_IMPORT = /from '[^']*\/test-support\//u;

function shippedModules(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      return UNSHIPPED_FOLDERS.has(entry.name) ? [] : shippedModules(file);
    }
    return entry.name.endsWith('.mts') && !entry.name.includes('.test.') ? [file] : [];
  });
}

function awaitsAtTopLevel(node: ts.Node): boolean {
  if (ts.isFunctionLike(node) || ts.isClassLike(node)) {
    return false;
  }
  return ts.isAwaitExpression(node) || (ts.forEachChild(node, awaitsAtTopLevel) ?? false);
}

function isProcessEntry(text: string, file: string): boolean {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  return source.statements.some(
    (statement) =>
      (ts.isExpressionStatement(statement) && /\bprocess\./u.test(statement.getText(source))) ||
      awaitsAtTopLevel(statement),
  );
}

function importedModules(): string[] {
  return shippedModules(LANGUAGE_ROOT).filter((file) => {
    const text = readFileSync(file, 'utf8');
    return !(
      TOOL_CONFIG.test(file) ||
      TEST_SUPPORT_IMPORT.test(text) ||
      isProcessEntry(text, file)
    );
  });
}

describe('TypeScript modules at import', () => {
  it('do not read the package policy', () => {
    const result = spawnSync(process.execPath, [IMPORTER], {
      input: JSON.stringify(importedModules()),
      cwd: LANGUAGE_ROOT,
      encoding: 'utf8',
      env: { ...process.env, [HEAD_POLICY_ENV]: path.join(LANGUAGE_ROOT, 'missing-policy.json') },
      timeout: 120_000,
    });

    expect(result.stdout).toBe('');
  });
});

const FINGERPRINT = path.join(import.meta.dirname, 'test-support/policy-fingerprint.mts');
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-policy-switch-')));

const POLICIES = {
  first: {
    layout: { sourceRoots: ['src'] },
    libraries: { validation: ['zod'] },
    tools: { tests: { runner: 'vitest' } },
  },
  second: {
    layout: { sourceRoots: ['lib'], featureRoots: ['lib/parts'] },
    libraries: { validation: ['valibot'] },
    tools: { tests: { runner: 'node' } },
  },
};

function policyFile(name: keyof typeof POLICIES): string {
  const file = path.join(root, `${name}.json`);
  writeFileSync(file, JSON.stringify(POLICIES[name]));
  return file;
}

function fingerprints(policyFiles: readonly string[]): unknown[] {
  const result = spawnSync(process.execPath, [FINGERPRINT, ...policyFiles], {
    cwd: path.join(root, 'project'),
    encoding: 'utf8',
    timeout: 60_000,
  });
  expect(result.status).toBe(0);
  return result.stdout.trimEnd().split('\n').map(parseJson);
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('one process serving two packages', () => {
  it('gives the second package the same results as a process of its own', () => {
    const features = path.join(root, 'project/src/main/features/orders');
    mkdirSync(features, { recursive: true });
    writeFileSync(path.join(features, 'orders.test.tsx'), '');
    const first = policyFile('first');
    const second = policyFile('second');

    const [firstShared, secondShared] = fingerprints([first, second]);
    const [secondAlone] = fingerprints([second]);

    expect(secondShared).toEqual(secondAlone);
    expect(firstShared).not.toEqual(secondShared);
  });
});
