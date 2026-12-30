import path from 'node:path';
import { writtenFile } from '../../../../../../shared/engine/engine-run.mts';
import { withFrozenReads } from '../../../../../../shared/values/caching/frozen-reads.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import type { PlanGroup } from '../../plan/oxlint-shapes.mts';
import { reactSettings } from '../../plan/react-version.mts';
import { NARROWED_KEYS_RULE } from '../narrowed-keys/narrowed-keys.mts';
import {
  isTestingLibraryRule,
  UTILS_MODULE_SETTING,
} from '../testing-library/testing-library-scope.mts';
import { TYPE_AWARE_RULE } from '../type-aware/type-aware-rules.mts';
import type { EnginePass, EngineRules } from './chosen-rules.mts';
import type { EngineRequests } from './engine-requests.mts';

export type EngineCall = {
  readonly argumentList: readonly string[];
  readonly files: readonly string[];
  readonly out: string;
};

type SharedSettings = {
  readonly columnOf: (setting: string) => string;
  readonly text: () => string;
};

function sharedSettings(): SharedSettings {
  const columns = new Map<string, string>();
  return {
    columnOf: (setting) => {
      const known = columns.get(setting);
      if (known !== undefined) {
        return known;
      }
      const column = `#${String(columns.size)}`;
      columns.set(setting, column);
      return column;
    },
    text: () => [...columns.keys(), ''].join('\n'),
  };
}

type GroupRequest = Pick<SharedSettings, 'columnOf'> &
  Pick<EngineRules, 'typeAware'> & {
    readonly chosen: ReadonlySet<string>;
    readonly locked: ReadonlySet<string>;
  };

function rulesOn({ rules }: PlanGroup, chosen: ReadonlySet<string>, requests: EngineRequests) {
  const on = Object.keys(rules).filter((ruleId) => chosen.has(ruleId));
  return `rules=${on.map(requests.engineRuleName).sort().join(',')}`;
}

function groupLines(
  { projectRoot, environment, requests }: EnginePass,
  group: PlanGroup,
  { chosen, locked, typeAware, columnOf }: GroupRequest,
): (readonly [string, string])[] {
  const project = { root: projectRoot, environment, globals: group.globals ?? {} };
  const value = fieldOf(group.settings, UTILS_MODULE_SETTING);
  const fallback = Object.keys(group.rules).some((id) => chosen.has(id) && isTestingLibraryRule(id))
    ? [`testing-library/fallback-utils-module=${typeof value === 'string' ? value : ''}`]
    : [];
  const typeAwareSetting = typeAware.settings.get(group);
  const shared = [
    ...fallback,
    ...reactSettings(group, projectRoot, chosen),
    ...requests.regexpSettings(group, chosen),
    ...requests.vitestSettings(group, chosen),
    ...requests.jestSettings(group, chosen),
    ...requests.formatjsSettings(group, chosen),
    ...requests.browserTestSettings(group, chosen),
    ...(typeAwareSetting === undefined ? [] : [typeAwareSetting]),
  ].map(columnOf);
  const on = columnOf(rulesOn(group, chosen, requests));
  return group.files.map((file) => {
    const filename = path.join(projectRoot, file);
    const own = requests.engineSettings({ rules: group.rules, filename, chosen, project });
    const named = locked.has(file) ? [on] : [];
    return [file, [filename, file, ...own.map(columnOf), ...shared, ...named].join('\t')];
  });
}

function askedGroups({ plan }: EnginePass, rules: EngineRules, chosen: ReadonlySet<string>) {
  return plan.groups.filter(
    (group) =>
      rules.typeAware.settings.has(group) ||
      Object.keys(group.rules).some((id) => chosen.has(id)) ||
      group.files.some((file) => rules.narrowedFiles.has(file)),
  );
}

function ruleNames({ requests }: EnginePass, rules: EngineRules): string {
  return [
    ...rules.ids.map(requests.engineRuleName),
    ...(rules.narrowedFiles.size > 0 ? [NARROWED_KEYS_RULE] : []),
    ...(rules.typeAware.ids.size > 0 ? [TYPE_AWARE_RULE] : []),
  ].join(',');
}

/**
 * Writes what the engine is asked about each file, and says how to ask it. A file is told which rules its config has
 * on, unless a comment in it can turn on more.
 */
export function engineCall(pass: EnginePass, rules: EngineRules): EngineCall {
  const { plan, directory } = pass;
  const chosen = new Set(rules.ids);
  const settings = sharedSettings();
  const request = {
    chosen,
    locked: new Set(plan.noInlineConfig),
    typeAware: rules.typeAware,
    columnOf: settings.columnOf,
  };
  const lines = withFrozenReads(
    () =>
      new Map(
        askedGroups(pass, rules, chosen).flatMap((group) => groupLines(pass, group, request)),
      ),
  );
  const listed = [...lines].sort(([left], [right]) => left.localeCompare(right));
  const list = writtenFile(
    path.join(directory, 'files.tsv'),
    listed.map(([, line]) => `${line}\n`).join(''),
  );
  const shared = writtenFile(path.join(directory, 'settings.txt'), settings.text());
  const out = path.join(directory, 'findings.json');
  const scope = rules.testingLibrary ? ['--testing-library-scope'] : [];
  const endToEnd = plan.endToEndRoot === undefined ? [] : ['--end-to-end-root', plan.endToEndRoot];
  const read = ['--files', list, '--settings', shared, '--rules', ruleNames(pass, rules)];
  return {
    argumentList: [...read, ...scope, ...endToEnd, '--out', out],
    files: listed.map(([file]) => file),
    out,
  };
}
