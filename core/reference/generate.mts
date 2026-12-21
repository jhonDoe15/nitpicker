import { existsSync, readFileSync } from 'node:fs';
import * as prettier from 'prettier';
import { encodePage, REFERENCE_DATA_DIRECTORY } from '../../shared/reference/store.mts';
import { containedPath as untypedContainedPath } from '../../shared/paths/contained-path.mts';
import { PAGES } from '../../shared/reference/pages.mts';
import { buildReference } from './build.mts';
import { renderReference } from './render.mts';
import type { FixSources, ReferenceEntry } from './build.mts';
import { REFERENCE_SOURCES } from '../languages/reference-sources.mts';

const containedPath: (
  root: string,
  relative: string,
  options: { readonly outside: (relative: string) => string },
) => string = untypedContainedPath;
const pageData: (entries: readonly ReferenceEntry[]) => unknown = encodePage;
const dataDirectory: string = REFERENCE_DATA_DIRECTORY;
const pageIds: readonly { readonly id: string }[] = PAGES;
const parseJson: (text: string) => unknown = JSON.parse;

const { ruff } = REFERENCE_SOURCES.python;
const { toolText } = REFERENCE_SOURCES.java;
const { eslintInventory } = REFERENCE_SOURCES.typescript;

export const installedRuffRules = ruff.installedRules;
export const { isOlderVersion, withSelectedNewerRules } = ruff;
export const readRuffSnapshot = ruff.readSnapshot;
export const RUFF_RULES_FILE = ruff.rulesFile;
export const liveToolText = toolText.live;
export const TOOL_TEXT_TOOLS = toolText.tools;
export const toolTextFile = toolText.file;
export const liveEslintInventory = eslintInventory.live;
export const writeEslintInventory = eslintInventory.write;

const JSON_FILE = /\.json$/u;

function insideRepository(repositoryRoot: string, file: string): string {
  return containedPath(repositoryRoot, file, {
    outside: (relative) => `The generated file ${relative} is outside the repository`,
  });
}

export async function formattedText(
  repositoryRoot: string,
  file: string,
  text: string,
): Promise<string> {
  const target = insideRepository(repositoryRoot, file);
  const options = (await prettier.resolveConfig(target)) ?? {};
  return prettier.format(text, { ...options, filepath: target });
}

function dataFiles(entries: readonly ReferenceEntry[]): [string, string][] {
  const byPage = Map.groupBy(entries, ({ page }) => page);
  return pageIds.map(({ id }) => [
    `${dataDirectory}/${id}.json`,
    JSON.stringify(pageData(byPage.get(id) ?? [])),
  ]);
}

export function referenceDataFiles(
  repositoryRoot: string,
  fixSources?: FixSources,
): Map<string, string> {
  return new Map(dataFiles(buildReference(repositoryRoot, fixSources)));
}

export function referenceFiles(
  repositoryRoot: string,
  fixSources?: FixSources,
): Map<string, string> {
  const entries = buildReference(repositoryRoot, fixSources);
  return new Map([...dataFiles(entries), ...renderReference(entries)]);
}

function comparedText(file: string, text: string): string {
  return JSON_FILE.test(file) ? JSON.stringify(parseJson(text)) : text;
}

export function staleReferenceFiles(
  repositoryRoot: string,
  generated: ReadonlyMap<string, string>,
): string[] {
  return [...generated]
    .filter(([file, text]) => {
      const target = insideRepository(repositoryRoot, file);
      return (
        !existsSync(target) ||
        comparedText(file, readFileSync(target, 'utf8')) !== comparedText(file, text)
      );
    })
    .map(([file]) => file);
}
