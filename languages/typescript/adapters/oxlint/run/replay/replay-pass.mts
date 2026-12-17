import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { LintResult, Naming, Translation } from '../../plan/oxlint-shapes.mts';
import type { NodeReplay } from './node-replay.mts';

export { type NodeReplay, withNodeReplay } from './node-replay.mts';
import { replayedMessages } from './replayed-messages.mts';
import { decoratedRows } from './decorations/decorated-rows.mts';

export type ReplayHook = (results: readonly LintResult[], files: readonly string[]) => LintResult[];

function oxlintNames(ruleNames: ReadonlyMap<string, string>): (ruleId: string) => string {
  const byRule = new Map([...ruleNames].map(([oxlintName, ruleId]) => [ruleId, oxlintName]));
  return (ruleId) => byRule.get(ruleId) ?? ruleId;
}

/**
 * Adds, to the results of a plain oxlint pass, the engine rows of the rules Node replays for its
 * files, as oxlint's plugin host would have reported them.
 */
export function replayHook({
  stage,
  translation,
  naming,
  replay,
}: {
  readonly stage: string;
  readonly translation: Pick<Translation, 'replayed' | 'ruleNames' | 'replayDecorations'>;
  readonly naming: Pick<Naming, 'messageIdOf'>;
  readonly replay: NodeReplay | undefined;
}): ReplayHook | undefined {
  if (replay === undefined || translation.replayed.size === 0) {
    return undefined;
  }
  const replayNaming = {
    oxlintName: oxlintNames(translation.ruleNames),
    messageIdOf: naming.messageIdOf,
  };
  const root = path.resolve(stage);
  return (results, files) => {
    const byFile = Map.groupBy(results, ({ filePath }) => filePath);
    const replayed = files.flatMap((file): LintResult[] => {
      const rules = new Set(translation.replayed.get(file) ?? []);
      const full = path.resolve(root, file);
      if (!full.startsWith(root + path.sep)) {
        return [];
      }
      const rows = decoratedRows(replay, {
        rows: replay.rows.get(file) ?? [],
        rules,
        decorations: translation.replayDecorations?.get(file),
        filename: full,
      });
      const reported = (byFile.get(file) ?? []).flatMap(({ messages }) => messages);
      if (rows.length === 0) {
        return [];
      }
      const bytes = readFileSync(full);
      const source = { file, bytes, text: bytes.toString('utf8') };
      return [
        {
          filePath: file,
          messages: replayedMessages(source, { rows, reported, naming: replayNaming }),
        },
      ];
    });
    const touched = new Set(replayed.map(({ filePath }) => filePath));
    return [...results.filter(({ filePath }) => !touched.has(filePath)), ...replayed];
  };
}
