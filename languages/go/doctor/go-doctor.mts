import { checked, reportedVersion, versionFound } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck } from '../../../core/doctor/doctor-types.mts';

export function goDoctor(): readonly DoctorCheck[] {
  return [
    checked('go', undefined, () => {
      const pattern = /go version go(\d+(?:\.\d+)+)/u;
      return versionFound('go', {
        version: reportedVersion('go', { args: ['version'], pattern, shell: false }),
        at: 'go',
      });
    }),
  ];
}
