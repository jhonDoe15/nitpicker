import { readFileSync } from 'node:fs';
import path from 'node:path';
import { withFrozenReads } from '../../../../../../shared/values/caching/frozen-reads.mts';
import type { LintMessage, LintResult, Naming, Translation } from '../../plan/oxlint-shapes.mts';
import type { Pass } from '../pass-directives.mts';
import type { NodeReplay } from './node-replay.mts';

export { type NodeReplay, withNodeReplay } from './node-replay.mts';
import {
  type ReplayNaming,
  type StagedSource,
  replayedMessages,
  reportsOfNoUse,
} from './replayed-messages.mts';
import { decoratedRows } from './decorations/decorated-rows.mts';

export type LintedPass = Pass & { readonly files: readonly string[] };
export type ReplayHook = (passes: readonly LintedPass[]) => Pass[];

function oxlintNames(ruleNames: ReadonlyMap<string, string>): (ruleId: string) => string {
  const byRule = new Map([...ruleNames].map(([oxlintName, ruleId]) => [ruleId, oxlintName]));
  return (ruleId) => byRule.get(ruleId) ?? ruleId;
}

function bareName(ruleId: string): string {
  return ruleId.slice(ruleId.lastIndexOf('/') + 1);
}

type Replayed = {
  readonly stage: string;
  readonly translation: Pick<Translation, 'replayed' | 'ruleNames' | 'replayDecorations'>;
  readonly naming: Pick<Naming, 'messageIdOf'>;
  readonly replay: NodeReplay | undefined;
  readonly directiveFiles: readonly { readonly file: string }[];
};

type ReplayedPass = {
  readonly stage: string;
  readonly translation: Replayed['translation'];
  readonly replay: NodeReplay;
  readonly naming: ReplayNaming;
  readonly isReplayed: (ruleId: string) => boolean;
  readonly reportedIn: (source: StagedSource) => readonly LintMessage[];
};

function stagedSource(stage: string, file: string): StagedSource | undefined {
  const root = path.resolve(stage);
  const full = path.resolve(root, file);
  if (!full.startsWith(root + path.sep)) {
    return undefined;
  }
  const bytes = readFileSync(full);
  return { file, bytes, text: bytes.toString('utf8') };
}

function rowsOf(file: string, { stage, translation, replay, isReplayed }: ReplayedPass) {
  return decoratedRows(replay, {
    rows: replay.rows.get(file) ?? [],
    rules: new Set((translation.replayed.get(file) ?? []).filter(isReplayed)),
    decorations: translation.replayDecorations?.get(file),
    filename: path.resolve(stage, file),
  });
}

function replayedFile(
  { file, isChanged }: { readonly file: string; readonly isChanged: boolean },
  pass: ReplayedPass,
): LintResult[] {
  const rows = rowsOf(file, pass);
  const source = isChanged || rows.length > 0 ? stagedSource(pass.stage, file) : undefined;
  if (source === undefined) {
    return [];
  }
  const reported = pass.reportedIn(source);
  return [
    { filePath: file, messages: replayedMessages(source, { rows, reported, naming: pass.naming }) },
  ];
}

function withReplayed(results: readonly LintResult[], replayed: readonly LintResult[]) {
  const touched = new Set(replayed.map(({ filePath }) => filePath));
  return [...results.filter(({ filePath }) => !touched.has(filePath)), ...replayed];
}

function messagesByFile(results: readonly LintResult[]): (file: string) => LintMessage[] {
  const byFile = Map.groupBy(results, ({ filePath }) => filePath);
  return (file) => (byFile.get(file) ?? []).flatMap(({ messages }) => messages);
}

function plainReplay(
  { results, files }: LintedPass,
  replayed: Omit<ReplayedPass, 'reportedIn'>,
): LintResult[] {
  const messagesOf = messagesByFile(results);
  const pass = { ...replayed, reportedIn: ({ file }: StagedSource) => messagesOf(file) };
  return withReplayed(
    results,
    files.flatMap((file) => replayedFile({ file, isChanged: false }, pass)),
  );
}

function typeAwareReplay(
  passes: readonly LintedPass[],
  replayed: Omit<ReplayedPass, 'reportedIn'>,
  directiveFiles: ReadonlySet<string>,
): LintResult[] {
  const results = passes.flatMap((pass) => pass.results);
  const linted = new Set(passes.flatMap(({ files }) => files));
  const messagesOf = messagesByFile(results);
  const pass = {
    ...replayed,
    reportedIn: (source: StagedSource) =>
      linted.has(source.file) ? messagesOf(source.file) : reportsOfNoUse(source),
  };
  const answered = [...replayed.translation.replayed]
    .filter(([, rules]) => rules.some(replayed.isReplayed))
    .flatMap(([file]) => replayedFile({ file, isChanged: directiveFiles.has(file) }, pass));
  return withReplayed(results, answered).filter(({ messages }) => messages.length > 0);
}

type SplitReplay = {
  readonly replayed: Omit<ReplayedPass, 'reportedIn' | 'isReplayed'>;
  readonly isTypeAware: (ruleId: string) => boolean;
  readonly withDirectives: ReadonlySet<string>;
};

function replayedPasses(
  passes: readonly LintedPass[],
  { replayed, isTypeAware, withDirectives }: SplitReplay,
): Pass[] {
  const [plain, typeAware] = [
    passes.filter((pass) => !pass.typeAware),
    passes.filter((pass) => pass.typeAware),
  ];
  function isPlain(ruleId: string): boolean {
    return !isTypeAware(ruleId);
  }
  const answered = { ...replayed, isReplayed: isTypeAware };
  return [
    ...plain.map((pass) => ({
      typeAware: false,
      results: plainReplay(pass, { ...replayed, isReplayed: isPlain }),
    })),
    { typeAware: true, results: typeAwareReplay(typeAware, answered, withDirectives) },
  ];
}

/**
 * Adds the engine rows of the rules Node replays to the results of the oxlint passes, as oxlint would have reported
 * them: those of the type-aware rules to the type-aware pass, whose unused directives are compared with the plain
 * pass's.
 */
export function replayHook({
  naming: { messageIdOf },
  replay,
  directiveFiles,
  ...run
}: Replayed): ReplayHook | undefined {
  if (replay === undefined || run.translation.replayed.size === 0) {
    return undefined;
  }
  function isTypeAware(ruleId: string): boolean {
    return replay?.typeAware?.rules.has(ruleId) === true;
  }
  const pluginName = oxlintNames(run.translation.ruleNames);
  const naming = {
    oxlintName: (ruleId: string) => (isTypeAware(ruleId) ? bareName(ruleId) : pluginName(ruleId)),
    messageIdOf,
  };
  const split = {
    replayed: { ...run, replay, naming },
    isTypeAware,
    withDirectives: new Set(directiveFiles.map(({ file }) => file)),
  };
  return (passes) => withFrozenReads(() => replayedPasses(passes, split));
}
