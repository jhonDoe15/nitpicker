import { spawnSync } from 'node:child_process';
import { checked, ok, reportedVersion, versionFound } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { fieldOf, optionalText } from '../../../shared/values/readers.mts';
import { detectEnvironment, openEnvironment } from '../adapters/execution/python-environment.mts';
import type { Launcher } from '../adapters/typed/environment/launcher-types.mts';
import { PROBE_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';

const PYTHON = 'python';

const NEEDED_TOOLS = [PYTHON, 'ruff', 'coverage'];

function starts(launcher: Launcher, tool: string, { projectRoot, environment }: DoctorProject) {
  const { command, args, env } = launcher.launch(tool, ['--version']);
  const { error, status } = spawnSync(command, args, {
    cwd: projectRoot,
    env: { ...environment, ...env },
    stdio: 'ignore',
    timeout: PROBE_TIMEOUT_MS,
  });
  return error === undefined && status === 0;
}

function launcherOf({ projectRoot, config }: DoctorProject) {
  const setting = optionalText(fieldOf(config.python, 'environment'));
  const environment = detectEnvironment(projectRoot, setting);
  return { kind: environment.kind, launcher: openEnvironment(environment, projectRoot) };
}

function interpreterCheck(project: DoctorProject): DoctorCheck {
  return checked('Python', '"python.environment" in the config', () => {
    const { command, args, env } = launcherOf(project).launcher.launch(PYTHON, ['--version']);
    const version = reportedVersion(command, {
      args,
      pattern: /Python (\d+(?:\.\d+)+)/u,
      cwd: project.projectRoot,
      shell: false,
      environment: { ...project.environment, ...env },
    });
    return versionFound(PYTHON, { version, at: command });
  });
}

export function pythonDoctor(project: DoctorProject): readonly DoctorCheck[] {
  const environment = checked('Python environment', '"python.environment" in the config', () => {
    const { kind, launcher } = launcherOf(project);
    const missing = NEEDED_TOOLS.filter((tool) => !starts(launcher, tool, project));
    return missing.length === 0
      ? ok(kind)
      : { status: 'problem', found: `${kind}: ${missing.join(', ')} cannot start` };
  });
  return environment.status === 'ok' ? [environment, interpreterCheck(project)] : [environment];
}
