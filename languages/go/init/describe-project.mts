import type { InitProject } from '../../../core/init/init-types.mts';
import { readGoModule } from '../adapters/execution/go-module.mts';

function versionNotes(goVersion: string | undefined, toolchain: string | undefined): string[] {
  if (goVersion === undefined) {
    return [];
  }
  const also = toolchain === undefined ? '' : ` (toolchain ${toolchain})`;
  return [`go.mod asks for Go ${goVersion}${also}.`];
}

export function describeGoProject(projectRoot: string): InitProject {
  const module = readGoModule(projectRoot);
  const name = module?.module;
  return {
    preset: 'go',
    family: 'go',
    summary: name === undefined ? 'Go' : `Go, module ${name}`,
    notes: versionNotes(module?.goVersion, module?.toolchain),
  };
}
