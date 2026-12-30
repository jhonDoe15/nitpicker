import { GENERATOR_WORDS } from '../../../../shared/conventions/generated/generator-marker.mts';
import {
  type HeldWords,
  type MayHold,
  startWordSearch,
} from '../../../../shared/engine/words/files-with-words.mts';
import { neutralGit } from '../../../../shared/project-files/git-command.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { memoized } from '../../../../shared/values/caching/memoized.mts';
import { STARTING_WORDS } from '../eslint-config/started-files/source-starts.mts';
import { codeExtensionNames, SCOPED_PRESETS } from '../layout.mts';
import { PLAYWRIGHT_WORDS } from '../layout/end-to-end-policy/playwright-files.mts';

const CODE_FILE = new RegExp(`\\.(?:${codeExtensionNames.join('|')})$`, 'u');

const GROUPS = {
  generated: GENERATOR_WORDS,
  playwright: PLAYWRIGHT_WORDS,
  starts: STARTING_WORDS,
};

type SourceWords = Readonly<Record<keyof typeof GROUPS, MayHold>>;

type Search = () => HeldWords;

function heldSearch(): {
  readonly start: (search: Search) => void;
  readonly take: () => Search | undefined;
} {
  let held: Search | undefined;
  return {
    start(search) {
      held = search;
    },
    take() {
      const search = held;
      held = undefined;
      return search;
    },
  };
}

const searchAhead = memoized((_projectRoot: string) => heldSearch());

function searchFor(root: string, listed: readonly string[], mode: 'detached' | 'blocking'): Search {
  const files = listed.filter((file) => CODE_FILE.test(file));
  return files.length === 0 ? () => ({}) : startWordSearch({ root, files, groups: GROUPS }, mode);
}

/**
 * Starts the search over the tracked files, before the project is listed: on a cold disk reading them takes longer
 * than anything else that comes before the checks. A file it was not asked about counts as holding every word.
 */
export function startSourceWords(projectRoot: string, preset: string | undefined): void {
  if (!SCOPED_PRESETS.includes(preset)) {
    return;
  }
  const tracked = neutralGit(projectRoot, ['ls-files', '-z', '--cached']);
  if (tracked !== undefined) {
    const listed = tracked.stdout.split('\0');
    searchAhead(projectRoot).start(searchFor(projectRoot, listed, 'detached'));
  }
}

function answerOf(projectRoot: string): HeldWords {
  const ahead = searchAhead(projectRoot).take();
  return (ahead ?? searchFor(projectRoot, projectFilePaths(projectRoot), 'blocking'))();
}

/** Which files may hold the words of each group. The search is waited for at the first question. */
export function sourceWords(projectRoot: string): SourceWords {
  let answer: HeldWords | undefined;
  function mayHold(group: keyof SourceWords): MayHold {
    return (file) => {
      answer ??= answerOf(projectRoot);
      return answer[group]?.(file) ?? true;
    };
  }
  return {
    generated: mayHold('generated'),
    playwright: mayHold('playwright'),
    starts: mayHold('starts'),
  };
}
