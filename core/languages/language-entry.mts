import type { Analyzer } from '../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import type { Environment } from '../../shared/processes/environment.mts';
import type { SpanCommand } from '../../shared/engine/spans/function-spans.mts';
import type { Convention } from '../../shared/conventions/convention-types.mts';
import type { ConventionDefinition, StyleFactory } from '../conventions/typed/convention-types.mts';
import type { CheckCli } from '../cli-context.mts';
import type { InitProject } from '../init/init-types.mts';
import type { FixOutcome, FixSettings, PresetRule } from '../fix/typed/fix-types.mts';
import type { DoctorCheck, DoctorProject } from '../doctor/doctor-types.mts';

/** Notices about a change that a language adds to the report. */
export type ChangeNotices = (changedFiles: readonly string[]) => readonly string[];

type LanguageConventions = {
  readonly definitions: readonly Convention[];
  readonly styles: readonly StyleFactory[];
};

/** What core asks of a language whose code loads only when a project of its presets runs. */
export type LanguageEntry = {
  readonly analyzers: (config: NitpickerConfig, environment: Environment) => readonly Analyzer[];
  readonly configureAnalyzer: (analyzer: Analyzer, config: NitpickerConfig) => Analyzer;
  readonly fix: (settings: FixSettings) => FixOutcome;
  readonly notices?: (
    config: NitpickerConfig,
    headPolicy: unknown,
    projectRoot: string,
  ) => ChangeNotices;
  readonly conventions?: (preset: string) => LanguageConventions;
  readonly commands?: Readonly<Record<string, (cli: CheckCli) => number>>;
  readonly recipes?: readonly unknown[];
  readonly doctor?: (project: DoctorProject) => readonly DoctorCheck[];
  readonly describeProject?: (projectRoot: string) => InitProject;
  readonly headFacts?: (projectRoot: string, config: NitpickerConfig, host: object) => object;
};

/** A loaded entry module: each languages/<language>/entry.mts exports one. */
export type LanguageModule = { readonly entry: LanguageEntry };

type Labels = readonly string[];

/**
 * What core reads of a language without loading its entry: static data and cheap functions from
 * the language's catalog. Each languages/<language>/descriptor.mts exports one.
 */
export type LanguageDescriptor = {
  readonly validate?: (config: NitpickerConfig) => void;
  readonly conventions?: (preset: string) => readonly ConventionDefinition[];
  readonly labels?: (tool: string, rule: string) => Labels | undefined;
  readonly isTouchedRule?: (rule: string, finding?: { readonly tool?: string }) => boolean;
  readonly isBroadRule?: (tool: string, rule: string) => boolean;
  readonly lintTools?: readonly string[];
  readonly spanCommands?: readonly SpanCommand[];
  readonly fixers?: readonly PresetRule[];
  readonly layoutRoots?: (head: {
    readonly headPolicy: unknown;
    readonly headProjectRoot: string;
  }) => readonly string[];
};

/**
 * What the reference generator reads of a language: its rule entries and fix recipes. Each
 * languages/<language>/reference-source.mts exports one; only the generator and its tests load them.
 */
export type ReferenceSource = {
  readonly ruleEntries: () => readonly Readonly<Record<string, unknown>>[];
  readonly recipes?: readonly unknown[];
};
