import {
  appendFileSync,
  cpSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT as untypedPackageRoot } from '../tooling/tool-resolution.mts';
import { supportsRedirect as untypedSupportsRedirect } from '../../languages/typescript/typescript-api/api-redirect.mts';
import { fieldAt } from '../../scripts/json/fields.mts';
import { listOf, parseJson, textOf } from '../../shared/values/readers.mts';
import { consumerCommands, type CommandResult } from '../test-support/installed-consumer.mts';

const supportsRedirect: () => boolean = untypedSupportsRedirect;
const enabled = process.env['NITPICKER_INSTALLED_TEST'] === '1';
const packageRoot: string = untypedPackageRoot;
const floor = '5.0.4';
const manifest = parseJson(readFileSync(path.join(packageRoot, 'package.json'), 'utf8'));
const { command, checked } = consumerCommands({ ...process.env, NO_COLOR: '1' });

const development = (name: string) => textOf(fieldAt(manifest, 'devDependencies', name));

const tsconfig = {
  compilerOptions: {
    target: 'ES2022',
    module: 'ESNext',
    moduleResolution: 'node',
    lib: ['ES2022'],
    strict: true,
    skipLibCheck: true,
    types: ['node', 'vitest/globals'],
  },
  include: ['src/**/*', 'test/**/*'],
};

function commit(root: string, message: string): void {
  checked(root, 'git', ['add', '-A']);
  const identity = ['-c', 'user.name=Installed Test', '-c', 'user.email=test@example.invalid'];
  checked(root, 'git', [...identity, 'commit', '-qm', message]);
}

function consumer(root: string, tarball: string): void {
  cpSync(path.join(packageRoot, 'languages/typescript/preset/fixtures/strict-clean'), root, {
    recursive: true,
    filter: (source) => path.basename(source) !== 'node_modules',
  });
  writeFileSync(path.join(root, '.gitignore'), 'node_modules/\nreports/\n');
  writeFileSync(path.join(root, 'tsconfig.json'), `${JSON.stringify(tsconfig, null, 2)}\n`);
  writeFileSync(
    path.join(root, 'package.json'),
    JSON.stringify({
      name: 'nitpicker-installed-floor-consumer',
      private: true,
      type: 'module',
      devDependencies: {
        nitpicker: `file:${tarball}`,
        typescript: floor,
        vitest: development('vitest'),
        '@vitest/coverage-v8': development('@vitest/coverage-v8'),
        '@types/node': development('@types/node'),
      },
    }),
  );
  checked(root, 'npx', ['--yes', 'npm@11', 'install', '--no-audit', '--no-fund']);
}

const suite = enabled && supportsRedirect() ? describe : describe.skip;
suite(`packed nitpicker on a project on TypeScript ${floor}`, () => {
  let packRoot: string;
  let root: string;
  let run: CommandResult | undefined;
  const report = (name: string) =>
    parseJson(readFileSync(path.join(root, 'reports/change', name), 'utf8'));

  beforeAll(() => {
    packRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-packed-floor-'));
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker consumer-floor-'));
    checked(packageRoot, 'npm', ['pack', '--pack-destination', packRoot]);
    const tarball = path.join(packRoot, readdirSync(packRoot)[0] ?? '');
    checked(root, 'git', ['init', '-q', '-b', 'main']);
    consumer(root, tarball);
    commit(root, 'baseline');
    checked(root, 'git', ['switch', '-qc', 'change']);
    appendFileSync(
      path.join(root, 'src/main/features/greeting/domain/greet.ts'),
      "\nexport const widened = ['a'] as readonly string[];\n",
    );
    commit(root, 'change');
    run = command(root, 'npx', [
      '--no-install',
      'nitpicker',
      '--base',
      'main',
      '--output',
      path.join(root, 'reports/change'),
    ]);
  }, 900_000);
  afterAll(() => {
    rmSync(packRoot, { recursive: true, force: true });
    rmSync(root, { recursive: true, force: true });
  }, 120_000);

  it('runs every analyzer with no tool error and reports the change', () => {
    expect(run?.status, run?.output).toBe(1);
    expect(listOf(report('tool-errors.json'))).toEqual([]);
    expect(
      listOf(report('new-findings.json'))
        .map((found) => `${textOf(fieldAt(found, 'tool'))}/${textOf(fieldAt(found, 'rule'))}`)
        .toSorted(),
    ).toEqual(['dead-code/exports', 'eslint-lint/no-restricted-syntax']);
  });
});
