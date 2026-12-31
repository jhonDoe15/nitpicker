import { readErrorProneFindings } from '../../../adapters/errorprone/java-errorprone.mts';
import { lintedRoots, projectRoots } from '../../../adapters/reporting/typed/module-roots.mts';
import type { JavaFinding } from '../../../adapters/typed/java-values.mts';
import type { ModuleReport } from '../../typed/java-manifest.mts';

export type ErrorProneInputs = {
  readonly projectRoot: string;
  readonly modules: readonly ModuleReport[];
  readonly javaStyle: string;
};

export function errorProneByReport({
  projectRoot,
  modules,
  javaStyle,
}: ErrorProneInputs): Record<string, JavaFinding[]> {
  const roots = projectRoots(projectRoot);
  const caches = { declarations: new Map(), sourceLists: new Map() };
  return Object.fromEntries(
    modules.map((module) => [
      module.reportRoot,
      readErrorProneFindings({
        roots,
        javaStyle,
        modules,
        ...caches,
        reportRoot: module.reportRoot,
        manifest: module.manifest,
        module: { moduleDir: module.dir },
        lintedRoots: lintedRoots(module.manifest),
      }),
    ]),
  );
}
