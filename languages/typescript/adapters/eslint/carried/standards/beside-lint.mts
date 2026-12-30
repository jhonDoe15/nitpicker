/** Has the lint run the coding-standards check too, and gives the arguments of that check as a JSON list. */
export const STANDARDS_OPTION = '--coding-standards';

/** The arguments of a second lint, for the engine call that lints. Undefined when nothing asks for one. */
export type TakeBeside = () => Promise<readonly string[] | undefined>;

/** How a check has its engine lint answered by the call of the lint that carries it. */
export type BesideLint = {
  /** Whether the carrying call wrote the answer to `out`. Without it the check asks the engine itself. */
  readonly answered: (argumentList: readonly string[], out: string) => Promise<boolean>;
  /** Resolves once the engine is told, when there is time for work that would have held it up. */
  readonly told: Promise<unknown>;
};
