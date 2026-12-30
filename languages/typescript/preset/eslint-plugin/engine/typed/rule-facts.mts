import type { Environment } from '../../../../../../shared/processes/environment.mts';

export type FactProject = {
  readonly root: string;
  readonly environment: Environment;
  readonly globals?: Readonly<Record<string, string>>;
  /** The folder that the reported paths start in, when that is not the root. */
  readonly base?: string;
};

export type FileFacts = (
  filename: string,
  options: readonly unknown[],
  project: FactProject,
) => Record<string, string>;

export type GroupSettings = (
  options: readonly unknown[],
  project: FactProject,
) => Record<string, string>;

type Condition = (value: string, filename: string) => boolean;

type Conditions = Readonly<Record<string, Condition>>;

/**
 * What the engine is told for a rule: `settings` alike for every file with the same options, `facts` file by file.
 * With `asks` the engine works the facts of each file out itself, from the options and the project's description.
 */
export type EngineRule = {
  readonly settings?: GroupSettings;
  readonly facts?: FileFacts;
  readonly asks?: true;
  readonly conditions?: Conditions;
  readonly supports?: (options: readonly unknown[]) => boolean;
  readonly needs?: 'types';
  readonly sharedFacts?: true;
};
