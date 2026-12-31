import type { DocCommentsRead } from '../../doc-comments/doc-comment-findings.mts';
import type { CpdParser } from '../../../guards/cpd-duplicates.mts';
import type { ConsoleOptions } from '../../test-times/console-findings.mts';
import type { DeclarationCache } from '../../errorprone/fluent/fluent-returns.mts';
import type { SourceLists } from '../../errorprone/lombok/source-text.mts';
import type { buildViews } from '../../kotlin/review-rules/build-view.mts';
import type { DependencyUsage } from '../../../builds/classes/usage/engine-usage.mts';
import type { JavaManifest, ModuleReport } from '../../../builds/typed/java-manifest.mts';
import type { ReportProject } from '../../../builds/typed/project-wide-views.mts';
import type { JavaPolicy } from '../../typed/java-values.mts';
import type { Fields } from '../../../../../shared/values/readers.mts';

type FileGate = (file: string) => boolean;
export type ModuleLimits = {
  readonly thresholds?: Readonly<Record<string, number>> | undefined;
  readonly exceptions?: readonly unknown[] | undefined;
  readonly modulePath?: string | undefined;
};
export type ReportPolicy = JavaPolicy & {
  readonly reportBase?: string;
  readonly report?: { readonly modules: readonly ModuleReport[]; readonly manifest: JavaManifest };
  readonly projects?: readonly ReportProject[];
  readonly reactorRoot?: string;
  readonly modulePath?: string;
  readonly projectWide?: false;
  readonly requireKotlin?: false;
  readonly classUses?: (() => unknown) | undefined;
  readonly cpdParser?: CpdParser | undefined;
};
export type ReportRun = {
  readonly kotlinBuild: ReturnType<typeof buildViews>;
  readonly foreignKeys: FileGate;
  readonly sequenceIds: FileGate;
  readonly declarations: DeclarationCache;
  readonly sourceLists: SourceLists;
  readonly cpdParser: CpdParser;
};
export type ReportingChoices = {
  readonly formatAdvice: unknown;
  readonly conventions: Fields | undefined;
  readonly javaStyle: string;
  readonly classLimits: ModuleLimits;
  readonly testTimes: Fields & { readonly modulePath: string | undefined };
  readonly featureLayout: { readonly layout: unknown; readonly modulePath: string };
  readonly testConsole: ConsoleOptions;
  readonly jacoco: string | undefined;
};
export type ModuleContext = ReportRun &
  ReportingChoices & {
    readonly projectRoot: string;
    readonly reactorRoot: string;
    readonly roots: readonly string[];
    readonly reportRoot: string;
    readonly manifest: JavaManifest;
    readonly module: { readonly moduleDir: string; readonly modulePath: string | undefined };
    readonly sourceRoots: readonly string[];
    readonly lintedRoots: readonly string[];
    readonly allSourceRoots: readonly string[];
    readonly modules: readonly ModuleReport[];
    readonly kotlin: boolean;
    readonly quick: boolean;
    readonly buildIndex: unknown;
    readonly mutationOff: boolean;
    readonly mainCheckstyle: string | undefined;
    readonly dependencyUsage: DependencyUsage;
    readonly docComments: DocCommentsRead;
  };
