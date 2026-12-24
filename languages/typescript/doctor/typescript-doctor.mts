import path from 'node:path';
import { checked, ok, whenStarts, type Found } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { jscpdBinary } from '../../../core/tooling/native-binary/jscpd-binary.mts';
import { replacedToolNotices } from '../../../core/tooling/native-binary/replaced-tool-notice.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { installedDependencies } from '../adapters/dependency-graph/installed-dependencies.mts';
import { detectPackageManager } from '../adapters/dependency-graph/dependency-install/detect.mts';
import { missingDependenciesMessage } from '../adapters/dependency-graph/dependency-install/install.mts';
import { tsgolintBinary } from '../adapters/oxlint/oxlint-process.mts';
import { findEngine } from '../../../shared/engine/engine-binary.mts';
import { typedLinterOf } from '../adapters/oxlint/programs/typed-linter/typed-linter-choice.mts';
import {
  compilerSetting,
  nativeCompilerPath,
  tsrsResolution,
  type TypeScriptCompiler,
} from '../adapters/typed-engine/compiler-binary.mts';
import { versionChecks } from './version-checks.mts';

const JSCPD = 'jscpd';
const TYPED_LINT = 'type-aware lint';

const WITHOUT_ENGINE = 'the engine that drops wrong reports of the linter inside tsrs is missing';
const LINTER_SETTING = '"tools.eslint.typedLinter" in the config';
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

function replacedOr(notices: readonly string[], found: Found): Found {
  return notices.length > 0 ? { status: 'replaced', found: notices.join(' ') } : found;
}

function compilerCheck({ config, environment }: DoctorProject): DoctorCheck {
  return checked('TypeScript compiler', COMPILER_SETTING, () => {
    const named = compilerSetting(config);
    const fallen = named === undefined ? tsrsResolution(PACKAGE_ROOT, environment) : undefined;
    const compiler: TypeScriptCompiler = named ?? (fallen?.file === undefined ? 'tsgo' : 'tsrs');
    const file = nativeCompilerPath({ compiler, environment });
    if (file === undefined) {
      return { status: 'problem', found: `${compiler} is not installed, or cannot start` };
    }
    const notices =
      fallen?.failure === undefined
        ? replacedToolNotices(compiler)
        : [`${fallen.failure.tool} cannot start (${fallen.failure.reason}); ${compiler} is used`];
    return whenStarts(file, replacedOr(notices, ok(`${compiler} at ${file}`)));
  });
}

function duplicatesCheck({ environment }: DoctorProject): DoctorCheck {
  return checked(JSCPD, undefined, () => {
    const file = jscpdBinary(environment);
    return replacedOr(replacedToolNotices(JSCPD), ok(`${file} starts`));
  });
}

function typedLintCheck({ config, environment }: DoctorProject): DoctorCheck {
  const override = '"tools.eslint.engine" in the config';
  if (fieldOf(fieldOf(config.tools, 'eslint'), 'engine') === 'eslint') {
    return { name: TYPED_LINT, status: 'skipped', found: 'ESLint lints instead', override };
  }
  return checked(TYPED_LINT, LINTER_SETTING, () => {
    const linter = typedLinterOf(config, environment);
    const unfiltered =
      linter.name === 'tsrs' && linter.byDefault && findEngine(environment) === undefined;
    if (linter.name === 'tsrs' && !unfiltered) {
      return whenStarts(linter.file, ok(`tsrs at ${linter.file}`));
    }
    const file = tsgolintBinary();
    const insteadOfTsrs = linter.name === 'tsrs' ? WITHOUT_ENGINE : linter.insteadOfTsrs;
    return whenStarts(
      file,
      insteadOfTsrs === undefined
        ? ok(`tsgolint at ${file}`)
        : { status: 'replaced', found: `${insteadOfTsrs}; tsgolint is used` },
      ['--help'],
    );
  });
}

export function typescriptDoctor(project: DoctorProject): readonly DoctorCheck[] {
  const enabled = project.analyzers;
  function used(
    name: string,
    analyzers: readonly string[],
    check: (project: DoctorProject) => DoctorCheck,
  ): DoctorCheck {
    return enabled === undefined || analyzers.some((analyzer) => enabled.has(analyzer))
      ? check(project)
      : { name, status: 'skipped', found: 'no enabled analyzer uses it' };
  }
  return [
    dependenciesCheck(project),
    ...versionChecks(project),
    used('TypeScript compiler', ['typescript-typecheck'], compilerCheck),
    used(JSCPD, ['duplicates'], duplicatesCheck),
    used(TYPED_LINT, ['eslint-lint', 'eslint-errors'], typedLintCheck),
  ];
}
