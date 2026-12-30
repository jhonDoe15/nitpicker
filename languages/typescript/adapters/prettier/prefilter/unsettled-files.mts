import { readFileSync } from 'node:fs';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { isFormattedJson, isJsonFile } from './json/formatted-json.mts';
import { isPrintedApart } from './known-differences.mts';
import { hasPlainJsonLayout, oxfmtConfig, printWidthOf } from './oxfmt-config.mts';
import { filesOxfmtChanges, printedByOxfmt, withOxfmtFolder } from './oxfmt-run.mts';
import { differsOnlyInJoinedUnions } from './unions/joined-unions.mts';

type PrefilterRequest = {
  readonly projectRoot: string;
  readonly liveProjectRoot: string;
  readonly configPath: string;
  readonly files: readonly string[];
};

type ScriptRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly width: number;
};

const SCRIPT = /\.[cm]?[jt]sx?$/u;
const OWN_DIRECTIVE = 'oxfmt-ignore';
const OPTION_LIKE = /^[!-]/u;

function isForOxfmt(file: string, text: string, width: number): boolean {
  return !(text.includes(OWN_DIRECTIVE) || isPrintedApart(file, text, width));
}

function sourceOf(projectRoot: string, file: string): string {
  return readFileSync(insideFolder(projectRoot, file, 'Prettier source'), 'utf8');
}

function changedByPrettier(
  { projectRoot, files, width }: ScriptRequest,
  config: string,
): readonly string[] | undefined {
  return withOxfmtFolder(config, (folder) => {
    const changed = filesOxfmtChanges(folder, projectRoot, files);
    if (changed === undefined || changed.length === 0) {
      return changed;
    }
    const texts = changed.map((file) => sourceOf(projectRoot, file));
    const printed = printedByOxfmt(folder, changed, texts);
    return changed.filter(
      (_file, index) =>
        !differsOnlyInJoinedUnions({
          text: textOf(texts[index]),
          split: textOf(printed[index]),
          width,
        }),
    );
  });
}

function isBundledPrettier(liveProjectRoot: string): boolean {
  return (
    resolveTool('prettier', { projectRoot: liveProjectRoot }).root === resolveTool('prettier').root
  );
}

export function unsettledFiles({
  projectRoot,
  liveProjectRoot,
  configPath,
  files,
}: PrefilterRequest): readonly string[] | undefined {
  const prettierConfig = readFileSync(configPath, 'utf8');
  const config = oxfmtConfig(prettierConfig);
  if (
    config === undefined ||
    !isBundledPrettier(liveProjectRoot) ||
    files.some((file) => OPTION_LIKE.test(file))
  ) {
    return undefined;
  }
  const width = printWidthOf(prettierConfig);
  const readsJson = hasPlainJsonLayout(prettierConfig);
  const scripts: string[] = [];
  const left: string[] = [];
  for (const file of files) {
    if (SCRIPT.test(file)) {
      (isForOxfmt(file, sourceOf(projectRoot, file), width) ? scripts : left).push(file);
    } else if (!(
      readsJson &&
      isJsonFile(file) &&
      isFormattedJson(file, sourceOf(projectRoot, file), width)
    )) {
      left.push(file);
    }
  }
  const differing =
    scripts.length === 0 ? [] : changedByPrettier({ projectRoot, files: scripts, width }, config);
  return differing === undefined ? undefined : [...left, ...differing].toSorted();
}
