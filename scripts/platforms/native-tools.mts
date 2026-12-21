import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import path from 'node:path';
import { jscpdBinary } from '../../core/tooling/native-binary/jscpd-binary.mts';
import { probeBinary } from '../../core/tooling/native-binary/probe.mts';
import { PACKAGE_ROOT, resolveTool } from '../../core/tooling/tool-resolution.mts';
import {
  compilerOf,
  nativeCompilerPath,
} from '../../languages/typescript/adapters/typed-engine/compiler-binary.mts';

const require = createRequire(path.join(PACKAGE_ROOT, 'package.json'));
const PROBE_TIMEOUT_MS = 30_000;
const EXE = process.platform === 'win32' ? '.exe' : '';

type Check = { readonly name: string; readonly run: () => string };

function started(file: string | undefined, name: string, args?: readonly string[]): string {
  if (file === undefined) {
    throw new Error(`${name} is not installed`);
  }
  const probe = probeBinary(file, args);
  if (!probe.usable) {
    throw new Error(`${name} cannot start: ${probe.reason}`);
  }
  return `started ${file}`;
}

function nodeTool(name: string): string {
  const script = resolveTool(name, { bin: 'bin/oxlint' }).binPath;
  const result = spawnSync(process.execPath, [script, '--version'], {
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
  });
  if (result.status !== 0) {
    throw new Error(`${name} cannot start: ${result.stderr.trim().split('\n')[0] ?? ''}`);
  }
  return 'started';
}

const CHECKS: readonly Check[] = [
  {
    name: 'tsrs or tsgo',
    run: () => {
      const compiler = compilerOf(undefined, process.env);
      return `${compiler} ${started(nativeCompilerPath({ compiler, environment: process.env }), compiler)}`;
    },
  },
  { name: 'jscpd', run: () => started(jscpdBinary(), 'jscpd') },
  { name: 'oxlint', run: () => nodeTool('oxlint') },
  {
    name: 'tsgolint',
    run: () =>
      started(
        require.resolve(`@oxlint-tsgolint/${process.platform}-${process.arch}/tsgolint${EXE}`),
        'tsgolint',
        ['--help'],
      ),
  },
];

function report(check: Check): boolean {
  try {
    process.stdout.write(`${check.name}: ${check.run()}\n`);
    return true;
  } catch (error) {
    process.stdout.write(
      `${check.name}: ${error instanceof Error ? error.message : String(error)}\n`,
    );
    return false;
  }
}

process.on('warning', (warning) => {
  process.stdout.write(`notice: ${warning.message}\n`);
});
const results = CHECKS.map(report);
process.exitCode = results.every(Boolean) ? 0 : 1;
