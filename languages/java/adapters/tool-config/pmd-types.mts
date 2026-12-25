import type { XmlElement } from '../../../../shared/ingest/report-records.mts';

export type RuleReference = { readonly file: string; readonly rule: string | undefined };

type RuleDefinition = {
  readonly file: string;
  readonly element: XmlElement;
  readonly testOnly?: true;
  readonly mainOnly?: true;
};

export type RuleCatalog = {
  readonly definitions: Map<string, RuleDefinition>;
  readonly covers: Map<string, Set<string>>;
  readonly mainCovers: Map<string, Set<string>>;
};

type NamedRule = readonly [string, XmlElement];

export type ProjectSplit = {
  readonly kept: XmlElement[];
  readonly replaced: string[];
  readonly main?: NamedRule[];
  readonly tests?: NamedRule[];
};

export type ProjectLayer = {
  readonly tests: Map<string, XmlElement>;
  readonly main: Map<string, XmlElement>;
  readonly replaced: string[];
  readonly ruleset: XmlElement;
};

export type PmdLayerInput = {
  readonly nitpickerPath: string;
  readonly nitpickerText: string;
  readonly testText: string;
  readonly mainPath: string;
  readonly mainText: string;
  readonly projectText: string | undefined;
  readonly projectWins: boolean;
  readonly assertionHelpers?: readonly string[];
};

export type LayerFilesOptions = {
  readonly project?: string | undefined;
  readonly projectWins: boolean;
  readonly assertionHelpers?: readonly string[];
  readonly directory: string;
};

type ProjectLayers =
  | { readonly project: string; readonly tests: string; readonly main: string }
  | { readonly project: undefined; readonly tests: undefined; readonly main: undefined };

/** The project, test and main layers exist together, or none of them does. */
export type PmdLayers = ProjectLayers & {
  readonly nitpicker: string;
  readonly replaced: string[];
  readonly overlaid: string[];
};

export type PmdLayerFiles = {
  readonly nitpicker: string | undefined;
  readonly project: string | undefined;
  readonly tests: string | undefined;
  readonly main: string | undefined;
  readonly overlaid: string[];
};

type PmdChoice = {
  readonly project?: string | undefined;
  readonly projectWins: boolean;
  readonly assertionHelpers?: readonly string[];
};

export type ProjectChoice = {
  readonly project: string | undefined;
  readonly projectWins: boolean;
  readonly assertionHelpers?: readonly string[];
};

export type RulesetsOptions = {
  readonly module: {
    readonly basedir: string;
    readonly buildDirectory?: string | undefined;
    readonly sourceRoots: readonly string[];
    readonly testSourceRoots: readonly string[];
  };
  readonly reportDir: string;
  readonly configs: { readonly pmd?: PmdChoice | undefined };
  readonly spring: boolean;
  readonly springData: boolean;
  readonly springRules?: string | undefined;
  readonly reactor: boolean;
};

export type PropertyDirectories = { readonly directory: string; readonly checkstyleBase: string };
