import { checked, ok } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { fieldOf, optionalText } from '../../../shared/values/readers.mts';
import { detectEnvironment, openEnvironment } from '../adapters/execution/python-environment.mts';

export function pythonDoctor({ projectRoot, config }: DoctorProject): readonly DoctorCheck[] {
  return [
    checked('Python environment', '"python.environment" in the config', () => {
      const setting = optionalText(fieldOf(config.python, 'environment'));
      const environment = detectEnvironment(projectRoot, setting);
      openEnvironment(environment, projectRoot);
      return ok(environment.kind);
    }),
  ];
}
