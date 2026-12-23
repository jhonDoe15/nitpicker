import path from 'node:path';
import { checked, ok, startedTool } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { applyDisable } from '../../../core/configuration/config.mts';
import { presetAnalyzers } from '../../../core/configuration/preset-analyzers.mts';
import { jscpdBinary } from '../../../core/tooling/native-binary/jscpd-binary.mts';
import { probeBinary } from '../../../core/tooling/native-binary/probe.mts';
import { replacedToolNotices } from '../../../core/tooling/native-binary/replaced-tool-notice.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { installedDependencies } from '../adapters/dependency-graph/installed-dependencies.mts';
import { detectPackageManager } from '../adapters/dependency-graph/package-managers/detect.mts';
import { missingDependenciesMessage } from '../adapters/dependency-graph/package-managers/install.mts';
import { tsgolintBinary } from '../adapters/oxlint/oxlint-process.mts';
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
    const folder = installedDependencies(projectRoot);
    return folder === undefined
      ? {
          status: 'problem',
          found: missingDependenciesMessage(manager, path.join(manager.root, 'node_modules')),
        }
      : ok(`${folder} (${manager.name})`);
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
    if (fallen?.failure !== undefined) {
      const { tool, reason } = fallen.failure;
      return { status: 'replaced', found: `${tool} cannot start (${reason}); ${compiler} is used` };
    }
    const notices = replacedToolNotices(compiler);
    return notices.length > 0
      ? { status: 'replaced', found: notices.join(' ') }
      : ok(`${compiler} at ${file}`);
  });
}

function duplicatesCheck({ environment }: DoctorProject): DoctorCheck {
  return checked('jscpd', undefined, () => {
    const file = jscpdBinary(environment);
    const notices = replacedToolNotices('jscpd');
    return notices.length > 0
      ? { status: 'replaced', found: notices.join(' ') }
      : ok(`${file} starts`);
  });
}

function typedLintCheck({ config }: DoctorProject): DoctorCheck {
  const override = '"tools.eslint.engine" in the config';
  if (fieldOf(fieldOf(config.tools, 'eslint'), 'engine') === 'eslint') {
    return { name: 'tsgolint', status: 'skipped', found: 'ESLint lints instead', override };
  }
  let file = '';
  const found = checked('tsgolint', override, () => {
    file = tsgolintBinary();
    return ok(file);
  });
  return found.status === 'ok' ? { ...startedTool('tsgolint', file, ['--help']), override } : found;
}

function enabledAnalyzers({ config, environment }: DoctorProject): ReadonlySet<string> | undefined {
  try {
    const analyzers = applyDisable(presetAnalyzers(config, undefined, environment), config);
    return new Set(analyzers.map(({ name }) => name));
  } catch {
    return undefined;
  }
}

export function typescriptDoctor(project: DoctorProject): readonly DoctorCheck[] {
  const enabled = enabledAnalyzers(project);
  const used = (
    name: string,
    analyzers: readonly string[],
    check: (project: DoctorProject) => DoctorCheck,
  ): DoctorCheck =>
    enabled === undefined || analyzers.some((analyzer) => enabled.has(analyzer))
      ? check(project)
      : { name, status: 'skipped', found: 'no enabled analyzer uses it' };
  return [
    dependenciesCheck(project),
    used('TypeScript compiler', ['typescript-typecheck'], compilerCheck),
    used('jscpd', ['duplicates'], duplicatesCheck),
    used('tsgolint', ['eslint-lint', 'eslint-errors'], typedLintCheck),
  ];
}
