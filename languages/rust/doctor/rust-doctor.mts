import { checked, ok, reportedVersion } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck } from '../../../core/doctor/doctor-types.mts';

export function rustDoctor(): readonly DoctorCheck[] {
  return [
    checked('cargo', undefined, () =>
      ok(reportedVersion('cargo', { args: ['--version'], pattern: /^cargo (\S+)/mu }) ?? 'starts'),
    ),
  ];
}
