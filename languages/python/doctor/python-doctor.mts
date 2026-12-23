import { spawnSync } from 'node:child_process';
import { checked, ok } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { fieldOf, optionalText } from '../../../shared/values/readers.mts';
import { detectEnvironment, openEnvironment } from '../adapters/execution/python-environment.mts';
import type { Launcher } from '../adapters/typed/environment/launcher-types.mts';
import { PROBE_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';

const NEEDED_TOOLS = ['python', 'ruff', 'coverage'];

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

export function pythonDoctor(project: DoctorProject): readonly DoctorCheck[] {
  const { projectRoot, config } = project;
  return [
    checked('Python environment', '"python.environment" in the config', () => {
      const setting = optionalText(fieldOf(config.python, 'environment'));
      const environment = detectEnvironment(projectRoot, setting);
      const launcher = openEnvironment(environment, projectRoot);
      const missing = NEEDED_TOOLS.filter((tool) => !starts(launcher, tool, project));
      return missing.length === 0
        ? ok(environment.kind)
        : { status: 'problem', found: `${environment.kind}: ${missing.join(', ')} cannot start` };
    }),
  ];
}
