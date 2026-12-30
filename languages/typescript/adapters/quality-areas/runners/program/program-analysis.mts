import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { toolErrorFinding } from '../../reporting/test-report.mts';

export function failure(options: QualityAreaOptions, rule: string, error: unknown): Finding[] {
  const message = error instanceof Error ? error.message : String(error);
  return [
    toolErrorFinding(options, {
      rule,
      message: `${rule} could not run: ${message}`,
      anchor: undefined,
    }),
  ];
}
