import {
  availabilityNotices,
  coChangeNotices,
} from '../../../shared/history/co-change/notices.mts';
import { CHANGE_HISTORY_TOOL } from '../../../shared/project-rules/hygiene-rules.mts';
import { languageEntry } from '../../languages/language-table.mts';
import { outsideRootsNotices } from '../../../languages/typescript/preset/notices/outside-roots-notice.mts';
import { projectFilePaths } from '../../../shared/project-files/project-files.mts';
import {
  LAYOUT_ROOT_KEYS,
  unmatchedLayoutRootNotices,
} from '../../../shared/notices/layout-roots-notice.mts';

import { uncheckedLanguageNotices } from './unchecked-languages.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { fieldOf, objectOf, textsOf } from '../../../shared/values/readers.mts';

const EXCLUDE_KEY = 'exclude';

type NoticeContext = { readonly mergeBaseSha?: string; readonly touchedPaths?: readonly string[] };
type Describer = (changedFiles: readonly string[], context?: NoticeContext) => readonly string[];
type Notices<Options> = (changedFiles: readonly string[], options: Options) => readonly string[];

const typescriptNotices: Notices<unknown> = outsideRootsNotices;
const layoutNotices: (layout: unknown, files: unknown) => readonly string[] =
  unmatchedLayoutRootNotices;
const layoutRootKeys: readonly string[] = LAYOUT_ROOT_KEYS;

const TYPESCRIPT_PRESETS = new Set([undefined, 'typescript']);

function languageDescriber(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): Describer | undefined {
  if (TYPESCRIPT_PRESETS.has(config.preset)) {
    return (changedFiles) => typescriptNotices(changedFiles, headPolicy);
  }
  return languageEntry(config.preset)?.notices?.(config, headPolicy, projectRoot);
}

function uncheckedDescriber(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): Describer {
  const request = {
    preset: config.preset,
    projectRoot,
    exclude: textsOf(fieldOf(headPolicy, EXCLUDE_KEY)),
  };
  return (changedFiles) => uncheckedLanguageNotices(changedFiles, request);
}

function layoutDescriber(layout: unknown, projectRoot: string): Describer | undefined {
  return layoutRootKeys.some((key) => fieldOf(layout, key) !== undefined)
    ? () => layoutNotices(layout, projectFilePaths(projectRoot))
    : undefined;
}

function runsCoChange(config: NitpickerConfig): boolean {
  return (
    config.history?.coChange === true && !textsOf(config['disable']).includes(CHANGE_HISTORY_TOOL)
  );
}

function coChangeDescriber(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): Describer | undefined {
  return runsCoChange(config)
    ? (changedFiles, { mergeBaseSha, touchedPaths } = {}) =>
        coChangeNotices({
          projectRoot,
          policy: objectOf(headPolicy),
          ref: mergeBaseSha,
          changedPaths: touchedPaths ?? changedFiles,
        })
    : undefined;
}

function policyNotices(headPolicy: unknown): readonly string[] {
  return textsOf(fieldOf(fieldOf(fieldOf(headPolicy, 'tools'), 'tests'), 'notices'));
}

export function noticeDescriber(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): Describer | undefined {
  const notices = policyNotices(headPolicy);
  const describers = [
    notices.length === 0 ? undefined : () => notices,
    languageDescriber(config, headPolicy, projectRoot),
    uncheckedDescriber(config, headPolicy, projectRoot),
    coChangeDescriber(config, headPolicy, projectRoot),
    layoutDescriber(fieldOf(headPolicy, 'layout'), projectRoot),
  ].filter((describer) => describer !== undefined);
  return describers.length === 0
    ? undefined
    : (changedFiles, context) => describers.flatMap((describe) => describe(changedFiles, context));
}

export function historyAvailabilityNotes(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): readonly string[] {
  if (!runsCoChange(config)) {
    return [];
  }
  return textsOf(availabilityNotices({ projectRoot, policy: objectOf(headPolicy) }));
}

export function snapshotNotes(
  config: NitpickerConfig,
  headPolicy: unknown,
  projectRoot: string,
): readonly string[] {
  return [
    ...policyNotices(headPolicy),
    ...historyAvailabilityNotes(config, headPolicy, projectRoot),
  ];
}
