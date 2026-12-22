import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { fixWorkingTree } from '../../../../../core/fix/run-fix.mts';
import { containedPath } from '../../../../../core/fix/typed/views/fix-views.mts';
import {
  fixOptions,
  topicRepository,
  type useGitFixtures,
} from '../../test-support/fix-test-support.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['typescript']);

type Texts = Readonly<Record<string, string>>;

export type CorpusRun = {
  readonly projectRoot: string;
  readonly before: Texts;
  readonly after: Texts;
  readonly notes: readonly string[];
  readonly toolErrors: readonly unknown[];
};

const FIXTURES = path.join(import.meta.dirname, '..', 'fixtures');
const MODULES = path.join(FIXTURES, 'modules');
const FOLDER = 'src/main/corpus';
const SUFFIX = '.ts.txt';

const COMMITTED = {
  'package.json': '{ "name": "corpus", "type": "module" }\n',
  'tsconfig.json': JSON.stringify({
    compilerOptions: {
      strict: true,
      module: 'nodenext',
      moduleResolution: 'nodenext',
      target: 'ES2024',
      lib: ['ES2024'],
      types: [],
      noEmit: true,
      noUncheckedIndexedAccess: true,
      exactOptionalPropertyTypes: true,
    },
    include: ['src'],
  }),
};

function corpusModules(): Texts {
  return Object.fromEntries(
    readdirSync(MODULES)
      .filter((name) => name.endsWith(SUFFIX))
      .toSorted()
      .map((name) => [
        `${FOLDER}/${name.slice(0, -'.txt'.length)}`,
        readFileSync(path.join(MODULES, name), 'utf8'),
      ]),
  );
}

export function expectedText(run: string, name: string): string | undefined {
  const file = containedPath(path.join(FIXTURES, 'expected'), `${run}/${path.basename(name)}.txt`);
  return existsSync(file) ? readFileSync(file, 'utf8') : undefined;
}

function textsIn(root: string, names: readonly string[]): Record<string, string> {
  return Object.fromEntries(
    names.map((name) => [name, readFileSync(containedPath(root, name), 'utf8')]),
  );
}

export async function fixedCorpus(
  createGitRepository: ReturnType<typeof useGitFixtures>['createGitRepository'],
  selectedRules: readonly string[] | undefined,
): Promise<CorpusRun> {
  const before = corpusModules();
  const repository = topicRepository(createGitRepository, COMMITTED, before);
  const result = await fixWorkingTree(
    fixOptions(repository.root, selectedRules === undefined ? {} : { selectedRules }),
  );
  const after = textsIn(repository.root, Object.keys(before));
  return {
    projectRoot: repository.root,
    before,
    after,
    notes: result.notes ?? [],
    toolErrors: result.toolErrors,
  };
}
