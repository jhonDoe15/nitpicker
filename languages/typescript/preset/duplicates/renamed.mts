import { realpathSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { jscpdIgnoreGlobs } from '../layout/source-root/root-paths.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { RENAMED_SETTINGS, withScratchTree } from '../../../../shared/renamed-clones/tree.mts';
import { codeExtensionNames, existingRoots } from '../layout.mts';
import {
  type JscpdSettings,
  renamedJscpdSettings,
} from '../../../../core/tooling/jscpd/config.mts';
import { readProjectFile, sourceFilesUnder } from '../../../../shared/renamed-clones/files.mts';
import { isGeneratedText } from '../../../../shared/rules/size/unwrappable-lines.mts';
import type { Environment } from '../../../../shared/engine/engine-files.mts';
import { type Unparsed, writeBlanked } from './blanked.mts';

const EXTENSIONS = codeExtensionNames.map((name) => `.${name}`);

function copyTokens({ minTokens, ignoreCase, ignorePattern }: JscpdSettings): number | undefined {
  const readsPlainText = ignoreCase !== true && listOf(ignorePattern).length === 0;
  return readsPlainText ? minTokens : undefined;
}

function isWritten(projectRoot: string, file: string): boolean {
  const text = readProjectFile(projectRoot, file);
  return text !== undefined && !isGeneratedText(text);
}

type RenamedDuplicates = {
  readonly report: unknown;
  readonly root: string;
  readonly unparsed: readonly Unparsed[];
};

export function renamedDuplicatesReport({
  projectRoot,
  config,
  runJscpd,
  environment,
}: {
  readonly projectRoot: string;
  readonly config: { readonly path: string[]; readonly [key: string]: unknown };
  readonly runJscpd: (run: { readonly configPath: string; readonly cwd: string }) => unknown;
  readonly environment: Environment;
}): RenamedDuplicates | undefined {
  const files = sourceFilesUnder(projectRoot, config.path, EXTENSIONS).filter((file) =>
    isWritten(projectRoot, file),
  );
  return withScratchTree(
    { track: trackTemporaryPath, untrack: untrackTemporaryPath },
    ({ tree, scratch }) => {
      const renamed = renamedJscpdSettings(config, RENAMED_SETTINGS);
      const copies = copyTokens(renamed);
      const written = { projectRoot, tree, dropsRows: false, copies, environment };
      const unparsed = writeBlanked(files, written);
      if (unparsed === undefined || files.length === 0) {
        return undefined;
      }
      const root = realpathSync(tree);
      if (existingRoots(tree, config.path).length === 0) {
        return { report: { duplicates: [] }, root, unparsed };
      }
      const output = path.join(scratch, 'report');
      const configName = '.nitpicker-renamed-jscpd.json';
      const settings = {
        ...renamed,
        ignore: jscpdIgnoreGlobs(config.path, listOf(config['ignore']).map(textOf)),
        path: ['.'],
        absolute: false,
        reporters: ['json'],
        output,
      };
      writeFileSync(path.join(tree, configName), `${JSON.stringify(settings)}\n`);
      runJscpd({ configPath: configName, cwd: tree });
      return {
        report: parseJson(readFileSync(path.join(output, 'jscpd-report.json'), 'utf8')),
        root,
        unparsed,
      };
    },
  );
}
