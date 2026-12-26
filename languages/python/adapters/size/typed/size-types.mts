import type { IngestedFinding } from '../../../ingest/typed/ingest-types.mts';
import type {
  ClassEntry,
  OtherModule,
  PythonModule,
} from '../../analysis/typed/python-graph-types.mts';

export type SizeFinding = IngestedFinding;
export type Depths = Map<string | undefined, number>;
export type Resolve = (entry: ClassEntry, written: string) => ClassEntry | undefined;
export type InheritanceDepth = (entry: ClassEntry) => number | undefined;
export type Hierarchy = {
  readonly parents: Map<ClassEntry, ClassEntry[]>;
  readonly children: Map<ClassEntry, ClassEntry[]>;
  readonly waiting: Map<ClassEntry, number>;
};
export type SettleContext = {
  readonly graph: Hierarchy;
  readonly depths: Map<ClassEntry, number>;
  readonly enqueue: (entry: ClassEntry) => void;
};
export type DepthEntry = { readonly path: string; readonly kind: string; readonly parts: string[] };
export type DepthOptions = {
  readonly thresholds?: { readonly folderDepth?: number };
  readonly exceptions?: readonly unknown[];
  readonly tests?: readonly Pick<OtherModule, 'file' | 'kind'>[];
  readonly sourceRoots?: readonly string[];
  readonly rootModules?: readonly PythonModule[] | undefined;
};
export type ClassLimitOptions = {
  readonly thresholds?: Readonly<Record<string, unknown>> | undefined;
  readonly exceptions?: readonly unknown[] | undefined;
};
