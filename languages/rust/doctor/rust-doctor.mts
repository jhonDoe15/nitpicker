import { checked, reportedVersion, versionFound } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';

const CARGO = 'cargo';

export function rustDoctor({ projectRoot }: DoctorProject): readonly DoctorCheck[] {
  return [
    checked(CARGO, undefined, () => {
      const version = reportedVersion(CARGO, {
        args: ['--version'],
        pattern: /^cargo (\S+)/mu,
        cwd: projectRoot,
        shell: false,
      });
      return versionFound('rust', { version, at: CARGO });
    }),
  ];
}
