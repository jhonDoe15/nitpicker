import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import type { Environment } from '../../shared/processes/environment.mts';

export type DoctorStatus = 'ok' | 'replaced' | 'skipped' | 'problem';

export type DoctorCheck = {
  readonly name: string;
  readonly status: DoctorStatus;
  readonly found: string;
  readonly override?: string | undefined;
};

export type DoctorProject = {
  readonly projectRoot: string;
  readonly config: NitpickerConfig;
  readonly environment: Environment;
};
