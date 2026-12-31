import {
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withGuardChecks,
  withoutSuppressedIds,
  suppressionsText,
  type Formatting,
} from './checkstyle-config.mts';
import { projectShare, type ProjectLayer } from './project/project-share.mts';
import { configKeys } from './project/config-modules.mts';
import type { RowTest } from './project/project-filters.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';

export type CheckstyleShare = {
  readonly rules: string;
  readonly engine: string;
  readonly checkstyle: string | undefined;
  readonly isSuppressed?: RowTest;
};
export type ShareRequest = {
  readonly config: string;
  readonly bundled: string;
  readonly guards: readonly string[];
  readonly project?: ProjectLayer | undefined;
};

const FORMATTED_RULES = 'Checkstyle';
const UNFORMATTED_RULES = [
  [undefined, 'CheckstyleLayout2'],
  ['4', 'CheckstyleLayout4'],
  ['tab', 'CheckstyleLayout'],
] as const;

const ADDED_RULES = 'CheckstyleAdded';
const ADDED = [
  'EmptyStatement',
  'EqualsHashCode',
  'IllegalImport',
  'LocalFinalVariableName',
  'RedundantImport',
  'RedundantModifier',
  'SimplifyBooleanExpression',
  'SimplifyBooleanReturn',
];
const TREE_WALKER = '<module name="TreeWalker">';

export function checkstyleShare({
  config,
  bundled,
  guards,
  project,
}: ShareRequest): CheckstyleShare | undefined {
  const nitpicker = nitpickerCheckstyleConfig(bundled);
  function written(text: string, formatting: Formatting): string {
    return withGuardChecks(reportingCheckstyleConfig(text, formatting), guards);
  }
  const formatted = written(nitpicker, 'formatted');
  if (config === formatted || config === written(nitpicker, 'spring')) {
    return { rules: FORMATTED_RULES, engine: config, checkstyle: undefined };
  }
  function layoutAnswers([indentation, layout]: (typeof UNFORMATTED_RULES)[number]): Answers {
    return {
      rules: `${FORMATTED_RULES},${layout}`,
      answered: written(unformattedCheckstyle(nitpicker, indentation), 'unformatted'),
    };
  }
  const layout = UNFORMATTED_RULES.find((rule) => layoutAnswers(rule).answered === config);
  if (layout !== undefined) {
    return {
      rules: layoutAnswers(layout).rules,
      engine: withoutSuppressedIds(config, suppressionsText('unformatted')),
      checkstyle: undefined,
    };
  }
  return (
    project &&
    fewestLeft(config, project, [
      { rules: FORMATTED_RULES, answered: formatted },
      ...UNFORMATTED_RULES.map(layoutAnswers),
    ])
  );
}

type Answers = { readonly rules: string; readonly answered: string };

function withAdded(config: string): string {
  const modules = ADDED.map((name) => `<module name="${name}"/>`);
  return config.replace(TREE_WALKER, (walker) => `${walker}${modules.join('')}`);
}

function rulesFor(rules: string, config: string): string {
  const keys = configKeys(config);
  return ADDED.some((name) => keys.has(name)) ? `${rules},${ADDED_RULES}` : rules;
}

function fewestLeft(
  config: string,
  project: ProjectLayer,
  answers: readonly Answers[],
): CheckstyleShare | undefined {
  let fewest: (NonNullable<ReturnType<typeof projectShare>> & Pick<Answers, 'rules'>) | undefined;
  for (const { rules, answered } of answers) {
    const share = projectShare({ config, answered: withAdded(answered), ...project });
    if (share !== undefined && share.leftCount < (fewest?.leftCount ?? Infinity)) {
      fewest = { rules, ...share };
    }
  }
  return (
    fewest && {
      ...fewest,
      rules: rulesFor(fewest.rules, fewest.engine),
      engine: withoutSuppressedIds(fewest.engine, project.suppressions),
    }
  );
}
