import {
  mkdtempSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import {
  isToolInstalled,
  missingToolMessage,
  PACKAGE_ROOT,
  resolveTool,
  toolNameForPath,
} from './tool-resolution.mts';
import {
  applyLegacyInventory as untypedApplyLegacyInventory,
  configuredAnalyzers as untypedConfiguredAnalyzers,
} from '../../languages/typescript/preset/diff/configured-analyzers.mts';
import { callUntyped } from '../../shared/values/boundaries/untyped-call.mts';
import { fieldOf, messageOf, parseJson, textOf } from '../../shared/values/readers.mts';
import { runQualitySnapshot } from '../snapshot/run-snapshot.mts';

type ConfiguredAnalyzer = {
  name: string;
  resolveConfigurationHash: (root: string) => string;
  resolveVersion: (root: string) => string;
  createInvocation: (context: object) => { args: string[] };
};
function isConfigured(value: unknown): value is ConfiguredAnalyzer {
  return (
    typeof value === 'object' &&
    value !== null &&
    'name' in value &&
    typeof value.name === 'string' &&
    'createInvocation' in value &&
    typeof value.createInvocation === 'function'
  );
}

function configuredAnalyzers(): ConfiguredAnalyzer[] {
  const analyzers: readonly unknown[] = untypedConfiguredAnalyzers({});
  return analyzers.filter(isConfigured);
}

function applyLegacyInventory(
  analyzers: ConfiguredAnalyzer[],
  legacyInventory: string,
): ConfiguredAnalyzer[] {
  const applied: unknown = callUntyped(untypedApplyLegacyInventory, analyzers, legacyInventory);
  return Array.isArray(applied) ? applied.filter(isConfigured) : [];
}

const packageAnalyzers = configuredAnalyzers();
const temporaryRoots: string[] = [];
afterEach(() => {
  for (const root of temporaryRoots.splice(0)) rmSync(root, { recursive: true, force: true });
});

it('resolves installed tool versions and binaries outside snapshots', () => {
  const tool = resolveTool('eslint', { bin: 'bin/eslint.js' });
  expect(tool.version).toBe('10.9.1');
  expect(tool.binPath.startsWith(tool.root + path.sep)).toBe(true);
  const prettier = resolveTool('prettier', { bin: 'bin/prettier.cjs' });
  expect(prettier.binPath.startsWith(prettier.root + path.sep)).toBe(true);
  expect(resolveTool('vitest', { projectRoot: PACKAGE_ROOT }).version).toBe('4.1.12');
});

it('tells whether a project has a peer tool installed', () => {
  const withTypeScript = createTemporaryRoot('nitpicker-with-typescript-');
  const without = createTemporaryRoot('nitpicker-without-typescript-');
  writeManifest(path.join(withTypeScript, 'node_modules/typescript'), {
    name: 'typescript',
    version: '5.9.3',
  });

  expect(isToolInstalled('typescript', { projectRoot: withTypeScript })).toBe(true);
  expect(isToolInstalled('typescript', { projectRoot: without })).toBe(false);
  expect(isToolInstalled('eslint')).toBe(true);
});

it('accepts a peer TypeScript installed under an official distribution alias', () => {
  const aliased = createTemporaryRoot('nitpicker-aliased-typescript-');
  writeManifest(path.join(aliased, 'node_modules/typescript'), {
    name: '@typescript/typescript6',
    version: '6.0.2',
  });
  const swapped = createTemporaryRoot('nitpicker-swapped-typescript-');
  writeManifest(path.join(swapped, 'node_modules/typescript'), {
    name: '@someone/typescript6',
    version: '6.0.2',
  });

  expect(resolveTool('typescript', { projectRoot: aliased }).version).toBe('6.0.2');
  expect(() => resolveTool('typescript', { projectRoot: swapped })).toThrow(
    'Invalid installed tool package for typescript',
  );
});

it('names the npm 10 install failure when a Vitest peer is missing', () => {
  const hint =
    '. If npm 10 failed to install it with "reading \'edgesOut\'", install with npm 11 ' +
    '(`npx npm@11 install`) or use Vitest 5';

  expect(missingToolMessage('vitest', '/project')).toBe(
    `Required tool vitest is not installed from /project${hint}`,
  );
  expect(missingToolMessage('@vitest/coverage-v8', '/project')).toBe(
    `Required tool @vitest/coverage-v8 is not installed from /project${hint}`,
  );
  expect(missingToolMessage('typescript', '/project')).toBe(
    'Required tool typescript is not installed from /project',
  );
});

it('records the TypeScript version imported by structure instead of the consumer version', async () => {
  const liveProjectRoot = createTemporaryRoot('nitpicker-live-typescript-');
  const consumerTypeScriptVersion = '5.0.0-consumer';
  writeFileSync(path.join(liveProjectRoot, 'package.json'), '{"name":"consumer"}');
  writeManifest(path.join(liveProjectRoot, 'node_modules/typescript'), {
    name: 'typescript',
    version: consumerTypeScriptVersion,
  });
  const structureModule = path.join(
    PACKAGE_ROOT,
    'languages/typescript/preset/unused-api/findings.mjs',
  );
  const structureRequire = createRequire(structureModule);
  const importedTypeScriptVersion = fieldOf(
    parseJson(readFileSync(structureRequire.resolve('typescript/package.json'), 'utf8')),
    'version',
  );
  const structure = packageAnalyzers.find(({ name }) => name === 'structure');
  const typecheck = packageAnalyzers.find(({ name }) => name === 'typescript-typecheck');
  const report = await runQualitySnapshot({
    analyzers: [
      {
        ...structure,
        createInvocation: () => ({
          command: process.execPath,
          args: ['-e', 'process.stdout.write(JSON.stringify({ findings: [] }))'],
          cwd: PACKAGE_ROOT,
        }),
      },
    ],
    projectRoot: liveProjectRoot,
    policyRoot: PACKAGE_ROOT,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot,
    scope: undefined,
  });

  expect(typecheck?.resolveVersion(liveProjectRoot)).toBe(
    `${consumerTypeScriptVersion};@typescript/native@7.1.1-rc;${textOf(importedTypeScriptVersion)}`,
  );
  expect(report.summary.tools[0]?.version).toBe(importedTypeScriptVersion);
});

it('rejects tools resolved from a generated snapshot', () => {
  const snapshotRoot = createSnapshotRoot();
  writeManifest(path.join(snapshotRoot, 'node_modules/vitest'), {
    name: 'vitest',
    version: '4.1.11',
  });

  expect(() => resolveTool('vitest', { projectRoot: snapshotRoot })).toThrow(
    'must not resolve from an analyzed snapshot',
  );
});

it('rejects tools resolved from a reusable head checkout', () => {
  const cacheRoot = createTemporaryRoot('nitpicker-reusable-tool-');
  const snapshotRoot = path.join(
    cacheRoot,
    'nitpicker',
    'head-checkouts',
    '0123456789abcdef',
    'nitpicker-diff-head',
    'head',
  );
  writeManifest(path.join(snapshotRoot, 'node_modules/vitest'), {
    name: 'vitest',
    version: '4.1.11',
  });

  expect(() => resolveTool('vitest', { projectRoot: snapshotRoot })).toThrow(
    'must not resolve from an analyzed snapshot',
  );
});

it('requires a project root to resolve a peer tool', () => {
  expect(() => resolveTool('typescript')).toThrow(
    'Project root is required to resolve peer tool typescript',
  );
});

it('does not hide a broken peer tool manifest as a missing tool', () => {
  const broken = createTemporaryRoot('nitpicker-broken-typescript-');
  writeFileSync(path.join(broken, 'package.json'), '{not json');

  expect(() => isToolInstalled('typescript', { projectRoot: broken })).toThrow(
    /^Invalid package config /u,
  );
});

it('names a missing owned tool without a peer install hint', () => {
  const packageRoot = createOwnedToolPackage({
    declaredVersion: '1.2.3',
    installedVersion: '1.2.3',
  });
  rmSync(path.join(packageRoot, 'node_modules/owned-tool'), { recursive: true });

  expect(() => resolveTool('owned-tool', { packageRoot })).toThrow(
    `Required tool owned-tool is not installed from ${packageRoot}`,
  );
});

it('names a missing peer tool with the range to install', () => {
  const without = createTemporaryRoot('nitpicker-missing-typescript-');
  const manifest = parseJson(readFileSync(path.join(PACKAGE_ROOT, 'package.json'), 'utf8'));
  const peerRange = textOf(fieldOf(fieldOf(manifest, 'peerDependencies'), 'typescript'));
  const expected =
    `Required tool typescript is not installed from ${without}. ` +
    `Install typescript ${peerRange} as a dev dependency of the project.`;
  let message = '';

  try {
    resolveTool('typescript', { projectRoot: without });
  } catch (error) {
    message = messageOf(error);
  }

  expect(message.startsWith(expected)).toBe(true);
});

it('names the package a tool path belongs to, scoped or not', () => {
  expect(toolNameForPath('eslint/bin/eslint.js')).toBe('eslint');
  expect(toolNameForPath('@scope/tool/bin/tool.js')).toBe('@scope/tool');
});

it('rejects an owned tool whose installed version differs from its exact declaration', () => {
  const packageRoot = createOwnedToolPackage({
    declaredVersion: '1.2.3',
    installedVersion: '1.2.4',
  });

  expect(() => resolveTool('owned-tool', { packageRoot })).toThrow(
    'version 1.2.4 does not match declared 1.2.3',
  );
});

it('resolves an npm alias against the aliased package name and version', () => {
  const alias = { declaredVersion: 'npm:real-tool@2.0.0', installedName: 'real-tool' };
  const packageRoot = createOwnedToolPackage({ ...alias, installedVersion: '2.0.0' });
  expect(resolveTool('owned-tool', { packageRoot }).version).toBe('2.0.0');

  const drifted = createOwnedToolPackage({ ...alias, installedVersion: '2.0.1' });
  expect(() => resolveTool('owned-tool', { packageRoot: drifted })).toThrow(
    'version 2.0.1 does not match declared 2.0.0',
  );
  const renamed = createOwnedToolPackage({
    ...alias,
    installedName: 'owned-tool',
    installedVersion: '2.0.0',
  });
  expect(() => resolveTool('owned-tool', { packageRoot: renamed })).toThrow(
    'Invalid installed tool package for owned-tool',
  );
});

it('rejects a tool binary symlink that escapes its package', () => {
  const packageRoot = createOwnedToolPackage({
    declaredVersion: '1.2.3',
    installedVersion: '1.2.3',
  });
  const outsideRoot = createTemporaryRoot('nitpicker-outside-bin-');
  const outsideBin = path.join(outsideRoot, 'tool.js');
  writeFileSync(outsideBin, 'process.exit(0);');
  const binPath = path.join(packageRoot, 'node_modules/owned-tool/bin/tool.js');
  rmSync(binPath);
  symlinkSync(outsideBin, binPath);

  expect(() => resolveTool('owned-tool', { packageRoot, bin: 'bin/tool.js' })).toThrow(
    'binary must stay inside its package',
  );
});

it('rejects a snapshot tool symlink that points outside the temporary root', () => {
  const snapshotRoot = createSnapshotRoot();
  mkdirSync(path.join(snapshotRoot, 'node_modules'), { recursive: true });
  symlinkSync(
    path.join(PACKAGE_ROOT, 'node_modules/vitest'),
    path.join(snapshotRoot, 'node_modules/vitest'),
    'dir',
  );

  expect(() => resolveTool('vitest', { projectRoot: snapshotRoot })).toThrow(
    'must not resolve from an analyzed snapshot',
  );
});

it('includes a project-owned coding inventory in the selected policy hash', () => {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-inventory-')));
  temporaryRoots.push(root);
  const analyzer = packageAnalyzers.find(({ name }) => name === 'coding-standards');
  const resolveHash = (directory: string) => analyzer?.resolveConfigurationHash(directory);
  const original = resolveHash(root);
  writeFileSync(path.join(root, 'nitpicker.legacy.json'), '{"sites":[]}');
  expect(resolveHash(root)).not.toBe(original);
});

it('reads the legacy inventory from the configured path and ignores the old internal one', () => {
  const root = createTemporaryRoot('nitpicker-inventory-path-');
  const [analyzer] = applyLegacyInventory(
    packageAnalyzers.filter(({ name }) => name === 'coding-standards'),
    'config/legacy.json',
  );
  const original = analyzer?.resolveConfigurationHash(root);
  mkdirSync(path.join(root, 'languages/typescript/preset/coding-standards'), { recursive: true });
  writeFileSync(
    path.join(root, 'languages/typescript/preset/coding-standards/legacy-sites.json'),
    '{"sites":[]}',
  );
  writeFileSync(path.join(root, 'nitpicker.legacy.json'), '{"sites":[]}');
  expect(analyzer?.resolveConfigurationHash(root)).toBe(original);
  mkdirSync(path.join(root, 'config'));
  writeFileSync(path.join(root, 'config/legacy.json'), '{"sites":[]}');
  expect(analyzer?.resolveConfigurationHash(root)).not.toBe(original);
  const invocation = analyzer?.createInvocation({
    projectRoot: root,
    policyRoot: root,
    toolRoot: root,
    snapshot: 'head',
  });
  expect(invocation?.args.slice(-2)).toEqual(['--legacy-inventory', 'config/legacy.json']);
});

function createTemporaryRoot(prefix: string) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), prefix)));
  temporaryRoots.push(root);
  return root;
}

function createSnapshotRoot() {
  const root = path.join(createTemporaryRoot('nitpicker-diff-tool-'), 'base');
  mkdirSync(root);
  return root;
}

function createOwnedToolPackage({
  declaredVersion,
  installedVersion,
  installedName = 'owned-tool',
}: {
  declaredVersion: string;
  installedVersion: string;
  installedName?: string;
}) {
  const packageRoot = createTemporaryRoot('nitpicker-tool-package-');
  writeFileSync(
    path.join(packageRoot, 'package.json'),
    JSON.stringify({
      name: 'nitpicker-fixture',
      dependencies: { 'owned-tool': declaredVersion },
    }),
  );
  const toolRoot = path.join(packageRoot, 'node_modules/owned-tool');
  writeManifest(path.join(toolRoot), {
    name: installedName,
    version: installedVersion,
  });
  mkdirSync(path.join(toolRoot, 'bin'), { recursive: true });
  writeFileSync(path.join(toolRoot, 'bin/tool.js'), 'process.exit(0);');
  return packageRoot;
}

function writeManifest(packageRoot: string, manifest: object) {
  mkdirSync(packageRoot, { recursive: true });
  writeFileSync(path.join(packageRoot, 'package.json'), JSON.stringify(manifest));
}
