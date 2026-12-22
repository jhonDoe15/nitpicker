import { jscpdIgnoredNotices as untypedJscpdIgnoredNotices } from '../../../shared/conventions/tool-precedence.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

export const jscpdIgnoredNotices: (config: NitpickerConfig, projectRoot: string) => string[] =
  untypedJscpdIgnoredNotices;
