import type { PackagesInfo } from '../../workspace/workspace-types.mts';
import type { Chain } from '../typed/graph-types.mts';
import type { ProductionLayout } from '../typed/layout-views.mts';
import type { ProgramLayout } from '../../workspace/workspace-types.mts';

export type ScanLayout = ProgramLayout & ProductionLayout;

export type ScanAsked = {
  readonly projectRoot: string;
  readonly packagesInfo: PackagesInfo;
  readonly layout: ScanLayout;
  readonly environment?: NodeJS.ProcessEnv | undefined;
  readonly entryFiles: readonly string[];
  readonly publicFiles: (files: readonly string[]) => readonly string[];
  readonly walk: (
    directories: readonly string[],
    layout: ScanLayout,
    projectRoot: string,
  ) => readonly string[];
};

export type ScanUses = {
  readonly chains: readonly Chain[];
  readonly testUsed: ReadonlySet<string>;
  readonly surface: () => ReadonlySet<string>;
  readonly productionUsed: () => ReadonlySet<string>;
};
