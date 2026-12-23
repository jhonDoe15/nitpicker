import { existsSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { checked, ok, startedTool } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { jscpdBinary } from '../../../core/tooling/native-binary/jscpd-binary.mts';
import { probeBinary } from '../../../core/tooling/native-binary/probe.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { detectPackageManager } from '../adapters/dependency-graph/package-managers/detect.mts';
import { missingDependenciesMessage } from '../adapters/dependency-graph/package-managers/install.mts';
import {
  compilerSetting,
  nativeCompilerPath,
  tsrsResolution,
  type TypeScriptCompiler,
} from '../adapters/typed-engine/compiler-binary.mts';

const COMPILER_SETTING = '"tools.typescript.compiler" in the config';

function dependenciesCheck({ projectRoot }: DoctorProject): DoctorCheck {
  return checked('dependencies', undefined, () => {
    const manager = detectPackageManager(projectRoot);
    const folder = path.join(manager.root, 'node_modules');
    return existsSync(folder)
      ? ok(`${folder} (${manager.name})`)
      : { status: 'problem', found: missingDependenciesMessage(manager, folder) };
  });
}

function compilerCheck({ config, environment }: DoctorProject): DoctorCheck {
  return checked('TypeScript compiler', COMPILER_SETTING, () => {
    const named = compilerSetting(config);
    const fallen = named === undefined ? tsrsResolution(PACKAGE_ROOT, environment) : undefined;
    const compiler: TypeScriptCompiler = named ?? (fallen?.file === undefined ? 'tsgo' : 'tsrs');
    const file = nativeCompilerPath({ compiler, environment });
    if (file === undefined) {
      return { status: 'problem', found: `${compiler} is not installed` };
    }
    const probe = probeBinary(file);
    if (!probe.usable) {
      return { status: 'problem', found: `${compiler} cannot start: ${probe.reason}` };
    }
    return fallen?.failure === undefined
      ? ok(`${compiler} at ${file}`)
      : {
          status: 'replaced',
          found: `${fallen.failure.tool} cannot start (${fallen.failure.reason}); ${compiler} is used`,
        };
  });
}

function duplicatesCheck({ environment }: DoctorProject): DoctorCheck {
  return checked('jscpd', undefined, () => ok(`${jscpdBinary(environment)} starts`));
}

function typedLintCheck(): DoctorCheck {
  const name = `@oxlint-tsgolint/${process.platform}-${process.arch}`;
  const executable = process.platform === 'win32' ? 'tsgolint.exe' : 'tsgolint';
  const override = '"tools.eslint.engine" in the config';
  try {
    const require = createRequire(path.join(PACKAGE_ROOT, 'package.json'));
    const file = require.resolve(`${name}/${executable}`);
    return { ...startedTool('tsgolint', file, ['--help']), override };
  } catch {
    return { name: 'tsgolint', status: 'problem', found: `${name} is not installed`, override };
  }
}

export function typescriptDoctor(project: DoctorProject): readonly DoctorCheck[] {
  return [
    dependenciesCheck(project),
    compilerCheck(project),
    duplicatesCheck(project),
    typedLintCheck(),
  ];
}
