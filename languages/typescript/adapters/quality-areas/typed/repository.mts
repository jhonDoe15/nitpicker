import { type CruiseReport, reachModuleOf } from '../../typed/checks/static-checks.mts';

export type JscpdConfig = { readonly path: string[]; readonly [key: string]: unknown };
import {
  headJscpdSettings as untypedHeadJscpdSettings,
  layeredJscpdConfig as untypedLayeredJscpdConfig,
} from '../../../../../core/tooling/jscpd/config.mts';
import {
  layoutJscpdConfig,
  layoutKnipConfig,
} from '../../../preset/project-configs/typescript/layout-rewrites.mts';
import { graphImports as workspaceGraphImports } from '../../../preset/dependency-graph/workspace-imports.mts';

export type JscpdRun = (run: { readonly configPath: string; readonly cwd?: string }) => unknown;

export type RenamedReport = {
  readonly report: unknown;
  readonly root: string;
  readonly unparsed: readonly { readonly file: string; readonly reason: string }[];
};

export function layeredJscpdConfig(
  base: object,
  environment: Readonly<Record<string, string | undefined>>,
): Readonly<Record<string, unknown>> {
  return untypedLayeredJscpdConfig(base, untypedHeadJscpdSettings(environment));
}

export function graphImports(
  graph: CruiseReport,
  project: {
    readonly isSourceFile: (relativePath: string) => boolean;
    readonly projectRoot: string;
  },
): unknown {
  const modules: readonly unknown[] = Array.isArray(graph.modules) ? graph.modules : [];
  return workspaceGraphImports({ modules: modules.flatMap(reachModuleOf) }, project);
}

export { layoutJscpdConfig };

export { layoutKnipConfig };
