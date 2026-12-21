import { createRequire } from 'node:module';
import path from 'node:path';
import { jscpdBinary } from '../../core/tooling/native-binary/jscpd-binary.mts';
import { PACKAGE_ROOT, resolveTool } from '../../core/tooling/tool-resolution.mts';
import {
  compilerOf,
  nativeCompilerPath,
} from '../../languages/typescript/adapters/typed-engine/compiler-binary.mts';
import {
  type Check,
  executableSuffix,
  exitCodeOf,
  report,
  started,
  startedScript,
} from './probes/probes.mts';

const require = createRequire(path.join(PACKAGE_ROOT, 'package.json'));
const EXE = executableSuffix(process.platform);

function nodeTool(name: string): string {
  return startedScript(name, resolveTool(name, { bin: 'bin/oxlint' }).binPath);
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

process.on('warning', (warning) => {
  process.stdout.write(`notice: ${warning.message}\n`);
});
const results = CHECKS.map((check) => report(check, (text) => process.stdout.write(text)));
process.exitCode = exitCodeOf(results);
