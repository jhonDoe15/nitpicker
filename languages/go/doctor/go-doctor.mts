import { startedTool } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck } from '../../../core/doctor/doctor-types.mts';

export function goDoctor(): readonly DoctorCheck[] {
  return [startedTool('go', 'go', { args: ['version'], shell: false })];
}
