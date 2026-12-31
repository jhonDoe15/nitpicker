import { execFileSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { fieldAt } from '../scripts/json/fields.mts';
import { moduleImports } from '../scripts/typescript/module-graph.mts';
import { listOf, parseJson, textOf } from '../shared/values/readers.mts';
import { PAGE_IDS } from '../shared/reference/pages.mts';
import { REFERENCE_DATA_DIRECTORY } from '../shared/reference/store.mts';
import { PACKAGE_ROOT } from './tooling/tool-resolution.mts';

const GIT_LISTING_BYTES = 256 * 1024 * 1024;
const EMIT = 'scripts/typescript/emit.mjs';
const SHIP_COMPILERS = 'scripts/typescript/ship-compilers.mjs';
const RULE_DATA = PAGE_IDS.map((id) => `${REFERENCE_DATA_DIRECTORY}/${id}.json`);
const PREPACK = `node ${EMIT} && node scripts/reference/gen-rules.mjs --data && node ${SHIP_COMPILERS}`;

const TEST_ONLY_PATH =
  /(?:^|\/)(?:fixtures|test-support|__tests__|__pycache__)\/|\.test\.m[jt]s$|_test\.go$|\.pyc$/u;
const TEST_DATA_PATH = /^shared\/(?:.+-cases|exceptions\/engine\/rule-tools)\.json$/u;
const GENERATOR_ONLY_PATH = new RegExp(
  [
    '^core/reference/',
    '^shared/reference/(?:build|checks)/',
    '^languages/[^/]+/reference/',
    '^languages/[^/]+/reference-source\\.mts$',
    '^core/languages/reference-sources\\.mts$',
    '^core/fix/status/fix-status\\.mts$',
    '^languages/python/ruff/ruff-rules\\.json$',
    '^languages/java/gradle/rulesets/',
  ].join('|'),
  'u',
);
const REPOSITORY_CHECK_PATH = new RegExp(
  [
    '^languages/go/[^/]+/nitpicker\\.config\\.json$',
    '^languages/python/(?:nitpicker\\.config\\.json$|mypy\\.ini$|tests/)',
    '^languages/java/(?:\\.gitignore$|(?:build|settings)\\.gradle$)',
    '^languages/java/(?:nitpicker\\.config\\.json$|helper-tests/)',
  ].join('|'),
  'u',
);

function isNotShipped(relative: string): boolean {
  return [TEST_ONLY_PATH, TEST_DATA_PATH, GENERATOR_ONLY_PATH, REPOSITORY_CHECK_PATH].some(
    (pattern) => pattern.test(relative),
  );
}

function sourceFiles(root: string, directory: string): string[] {
  return readdirSync(path.join(root, directory), {
    withFileTypes: true,
  }).flatMap((entry) => {
    const relative = `${directory}/${entry.name}`;
    if (isNotShipped(`${relative}${entry.isDirectory() ? '/' : ''}`)) return [];
    if (entry.isDirectory()) {
      return sourceFiles(root, relative);
    }
    const source = path.join(root, relative.replace(/\.mjs$/u, '.mts'));
    const emitted = relative.endsWith('.mjs') && existsSync(source);
    if (entry.name === 'README.md' || emitted) return [];
    return statSync(path.join(root, relative)).isFile()
      ? [relative.replace(/\.mts$/u, '.mjs')]
      : [];
  });
}

function assertRuntimeFiles(root: string, files: ReadonlySet<string>): void {
  const folders = ['core', 'shared', 'languages'];
  const expected = ['package.json', ...folders.flatMap((folder) => sourceFiles(root, folder))];
  expect(
    expected.filter((relative) => !files.has(relative)),
    'missing runtime file',
  ).toEqual([]);
}

const HERMETIC_GIT = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' };

function checkoutCopy(): string {
  const missing = RULE_DATA.filter((file) => !existsSync(path.join(PACKAGE_ROOT, file)));
  if (missing.length > 0) {
    throw new Error(`${missing.join(', ')} missing: run npm run gen:rules -- --data`);
  }
  const copy = mkdtempSync(path.join(tmpdir(), 'nitpicker-pack-contents-'));
  const files = execFileSync(
    'git',
    ['ls-files', '-z', '--cached', '--others', '--exclude-standard'],
    {
      cwd: PACKAGE_ROOT,
      encoding: 'utf8',
      env: HERMETIC_GIT,
      maxBuffer: GIT_LISTING_BYTES,
      timeout: 30_000,
    },
  )
    .split('\0')
    .filter((file) => file !== '' && existsSync(path.join(PACKAGE_ROOT, file)));
  for (const file of files) {
    cpSync(path.join(PACKAGE_ROOT, file), path.join(copy, file));
  }
  for (const file of RULE_DATA) {
    cpSync(path.join(PACKAGE_ROOT, file), path.join(copy, file));
  }
  symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(copy, 'node_modules'), 'junction');
  return copy;
}

describe('npm package contents', () => {
  let packedFiles: ReadonlySet<string>;
  let copy: string | undefined;

  afterAll(() => {
    if (copy !== undefined) {
      rmSync(copy, { recursive: true, force: true });
    }
  });

  function packedCopy(): string {
    if (copy === undefined) {
      throw new Error('The checkout copy was not made');
    }
    return copy;
  }

  function inCopy(step: string, run: (packed: string) => void): void {
    try {
      run(packedCopy());
    } catch (error) {
      throw new Error(`${step} for the npm pack listing failed`, { cause: error });
    }
  }

  beforeAll(() => {
    copy = checkoutCopy();
  });

  beforeAll(() => {
    inCopy('Emitting the JavaScript', (packed) => {
      execFileSync(process.execPath, [EMIT], { cwd: packed, stdio: 'pipe', timeout: 120_000 });
    });
  });

  beforeAll(() => {
    inCopy('Shipping the compilers', (packed) => {
      execFileSync(process.execPath, [SHIP_COMPILERS], {
        cwd: packed,
        stdio: 'pipe',
        timeout: 120_000,
      });
    });
  });

  beforeAll(() => {
    inCopy('Listing the package', (packed) => {
      const listing = parseJson(
        execFileSync('npm', ['pack', '--dry-run', '--json', '--ignore-scripts'], {
          cwd: packed,
          encoding: 'utf8',
          timeout: 120_000,
        }),
      );
      packedFiles = new Set(
        listOf(fieldAt(listing, 0, 'files')).map((file) => textOf(fieldAt(file, 'path'))),
      );
    });
  });

  it('replays prepack: the emit runs in the copy, the rule data comes from the global setup', () => {
    const manifest = parseJson(readFileSync(path.join(PACKAGE_ROOT, 'package.json'), 'utf8'));
    expect(
      fieldAt(manifest, 'scripts', 'prepack'),
      'replay new prepack steps in the listing hook',
    ).toBe(PREPACK);
  });
  it('ships every module that a shipped module imports', () => {
    const modules = [...packedFiles].filter((file) =>
      /^(?:core|shared|languages)\/.*js$/u.test(file),
    );
    const imports = moduleImports(packedCopy(), modules);
    expect(imports.filter(({ target }) => !packedFiles.has(target))).toEqual([]);
  });
  it('fails when a runtime file is omitted from files', () => {
    const files = new Set(['package.json']);
    expect(() => {
      assertRuntimeFiles(packedCopy(), files);
    }).toThrow('missing runtime file');
  });
  it('classifies test-only paths, test data, Go test files, generator-only reference sources and Python bytecode by folder and file name', () => {
    expect(
      [
        'core/cli.mjs',
        'core/cli.test.mjs',
        'core/cli.test.mts',
        'core/diff/fixtures/fake-eslint-cli.mjs',
        'core/command/test-support/cli-harness.mjs',
        'languages/java/adapters/java-e2e/__tests__/java-preset-project.mjs',
        'languages/java/adapters/fixtures/fake-gradle.mjs',
        'languages/python/metrics/__pycache__/class_metrics.cpython-313.pyc',
        'languages/python/metrics/class_metrics.py',
        'core/reference/render.mjs',
        'core/command/reference/reference.mjs',
        'shared/reference/checks/check-entries.mjs',
        'shared/reference/build/text.mjs',
        'shared/reference/rules/java-pmd.json',
        'languages/java/reference/tool-text/pmd.json',
        'languages/typescript/reference/eslint-inventory.json',
        'languages/python/ruff/ruff-rules.json',
        'languages/java/reference/kotlin/detekt-default-rules.json',
        'languages/go/inspect/inspect_test.go',
        'languages/go/inspect/body.go',
        'shared/paths/glob-cases.json',
        'shared/exceptions/engine/rule-tools.json',
        'shared/unused-api/unused-api.json',
      ].filter(isNotShipped),
    ).toEqual([
      'core/cli.test.mjs',
      'core/cli.test.mts',
      'core/diff/fixtures/fake-eslint-cli.mjs',
      'core/command/test-support/cli-harness.mjs',
      'languages/java/adapters/java-e2e/__tests__/java-preset-project.mjs',
      'languages/java/adapters/fixtures/fake-gradle.mjs',
      'languages/python/metrics/__pycache__/class_metrics.cpython-313.pyc',
      'core/reference/render.mjs',
      'shared/reference/checks/check-entries.mjs',
      'shared/reference/build/text.mjs',
      'languages/java/reference/tool-text/pmd.json',
      'languages/typescript/reference/eslint-inventory.json',
      'languages/python/ruff/ruff-rules.json',
      'languages/java/reference/kotlin/detekt-default-rules.json',
      'languages/go/inspect/inspect_test.go',
      'shared/paths/glob-cases.json',
      'shared/exceptions/engine/rule-tools.json',
    ]);
  });
  it('ships the complete runtime tree without tests, fixtures, test support, bytecode or the lockfile', () => {
    assertRuntimeFiles(packedCopy(), packedFiles);
    expect(packedFiles.has('core/bin.mjs')).toBe(true);
    expect(packedFiles.has('shared/logic/sync/engine-answers.mjs')).toBe(true);
    expect([...packedFiles].filter((file) => file.endsWith('.mts'))).toEqual([]);
    expect(packedFiles.has('core/tooling/node-version/node-version.mjs')).toBe(true);
    expect(packedFiles.has('core/fix/run-fix.mjs')).toBe(true);
    expect(packedFiles.has('CHANGELOG.md')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/nitpicker.init.gradle')).toBe(true);
    expect(packedFiles.has('languages/java/detekt/nitpicker-detekt.yml')).toBe(true);
    expect(packedFiles.has('languages/python/ruff/nitpicker-ruff.toml')).toBe(true);
    expect(packedFiles.has('languages/python/adapters/python-runner.mjs')).toBe(true);
    expect(packedFiles.has('languages/python/ingest/coverage-reports/coverage-json.mjs')).toBe(
      true,
    );
    expect(packedFiles.has('languages/java/gradle/checkstyle-suppressions.xml')).toBe(true);
    expect(packedFiles.has('languages/python/rules/nitpicker_rules.py')).toBe(true);
    expect(packedFiles.has('languages/python/rules/rule-hints.mjs')).toBe(true);
    expect(packedFiles.has('languages/python/metrics/structure_metrics.py')).toBe(true);
    expect(packedFiles.has('languages/python/adapters/import-scan.py')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/spring-ruleset.xml')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/pmd-ruleset.xml')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/security/exclude.xml')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/security/jakarta-sinks.txt')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/security/spring-jdbc-sinks.txt')).toBe(true);
    expect(packedFiles.has('languages/java/gradle/security/path-sinks.txt')).toBe(true);
    expect(packedFiles.has('core/init/templates/github-workflow.yml')).toBe(true);
    expect(packedFiles.has('docs/agents-snippet.md')).toBe(true);
    expect(packedFiles.has('spec/config.schema.json')).toBe(true);
    expect(packedFiles.has('spec/findings.schema.json')).toBe(true);
    expect(packedFiles.has('spec/json-output.schema.json')).toBe(true);
    expect(packedFiles.has('spec/custom-rule.schema.json')).toBe(true);
    expect(packedFiles.has('shared/reference/rules/java-pmd.json')).toBe(true);
    expect(packedFiles.has('core/command/reference/reference.mjs')).toBe(true);
    expect(packedFiles.has('languages/go/inspect/go.mod')).toBe(true);
    expect(packedFiles.has('languages/go/inspect/main.go')).toBe(true);
    expect(
      [...packedFiles].filter((file) => isNotShipped(file) || file === 'package-lock.json'),
    ).toEqual([]);
  });
});
