import { checked, reportedVersion, versionFound } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';

export function rustDoctor({ projectRoot }: DoctorProject): readonly DoctorCheck[] {
  return [
    checked('cargo', undefined, () => {
      const version = reportedVersion('cargo', {
        args: ['--version'],
        pattern: /^cargo (\S+)/mu,
        cwd: projectRoot,
        shell: false,
      });
      return versionFound('rust', { version, at: 'cargo' });
    }),
  ];
}
