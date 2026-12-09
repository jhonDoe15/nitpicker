import type { Analyzer } from '../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import type { Convention } from '../../shared/conventions/convention-types.mts';
import type { StyleFactory } from '../conventions/typed/convention-types.mts';
import type { CheckCli } from '../cli-context.mts';
import type { InitProject } from '../init/init-types.mts';
import type { FixOutcome, FixSettings } from '../fix/typed/fix-types.mts';

/** Notices about a change that a language adds to the report. */
export type ChangeNotices = (changedFiles: readonly string[]) => readonly string[];

type LanguageConventions = {
  readonly definitions: readonly Convention[];
  readonly styles: readonly StyleFactory[];
};

/** What core asks of a language whose code loads only when a project of its presets runs. */
export type LanguageEntry = {
  readonly analyzers: (config: NitpickerConfig) => readonly Analyzer[];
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
  readonly describeProject?: (projectRoot: string) => InitProject;
  readonly headFacts?: (projectRoot: string, config: NitpickerConfig, host: object) => object;
};

/** A loaded entry module: each languages/<language>/entry.mts exports one. */
export type LanguageModule = { readonly entry: LanguageEntry };
