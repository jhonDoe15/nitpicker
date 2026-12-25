import type { InitProject } from '../../../core/init/init-types.mts';

export function describeRustProject(): InitProject {
  return { preset: 'rust', family: 'rust', summary: 'Rust, Cargo', notes: [] };
}
