import { startedTool } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck } from '../../../core/doctor/doctor-types.mts';

export function rustDoctor(): readonly DoctorCheck[] {
  return [startedTool('cargo', 'cargo')];
}
