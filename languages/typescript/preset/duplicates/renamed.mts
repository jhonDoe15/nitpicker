import { realpathSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { jscpdIgnoreGlobs } from '../layout/source-root/root-paths.mts';
import { typescriptApi } from '../../adapters/typed/typescript-program.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { RENAMED_SETTINGS, withNormalizedTree } from '../../../../shared/renamed-clones/tree.mts';
import { codeExtensionNames, existingRoots } from '../layout.mts';
import { renamedJscpdSettings } from '../../../../core/tooling/jscpd/config.mts';
import { sourceFilesUnder } from '../../../../shared/renamed-clones/files.mts';

const EXTENSIONS = codeExtensionNames.map((name) => `.${name}`);

export function renamedDuplicatesReport({
  projectRoot,
  config,
  runJscpd,
}: {
  readonly projectRoot: string;
  readonly config: { readonly path: string[]; readonly [key: string]: unknown };
  readonly runJscpd: (run: { readonly configPath: string; readonly cwd: string }) => unknown;
}): { readonly report: unknown; readonly root: string } | undefined {
  const files = sourceFilesUnder(projectRoot, config.path, EXTENSIONS);
  return withNormalizedTree(
    {
      projectRoot,
      files,
      syntaxOf: () => 'typescript',
      typescript: typescriptApi(),
      temporaryPaths: { track: trackTemporaryPath, untrack: untrackTemporaryPath },
    },
    ({ tree, scratch }) => {
      const roots = existingRoots(tree, config.path);
      if (roots.length === 0) {
        return undefined;
      }
      const output = path.join(scratch, 'report');
      const configName = '.nitpicker-renamed-jscpd.json';
      const settings = {
        ...renamedJscpdSettings(config, RENAMED_SETTINGS),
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
        root: realpathSync(tree),
      };
    },
  );
}
