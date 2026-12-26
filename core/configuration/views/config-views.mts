import { DESCRIPTORS } from '../../languages/descriptors.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

export const rejectMissingConfiguredBuild: (config: NitpickerConfig, projectRoot: string) => void =
  DESCRIPTORS.java.settings.rejectMissingConfiguredBuild;
