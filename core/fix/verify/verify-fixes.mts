import { COMPILE_TOOLS } from './analyzer-names.mts';
import {
  countFindings,
  findingKeyOf,
  judgeFindings,
  recipeRuns,
  withSharedFiles,
} from './judge-findings.mts';
import { fixesToLeaveOut } from './narrow/blame.mts';
import { restoreFiles, withOriginals } from './tree-states.mts';
import { fieldOf, messageOf, textsOf } from '../../../shared/values/readers.mts';
import { findingLabeler } from '../../labels/finding-labels.mts';
import type { Journal } from '../dry-run/journal-types.mts';
import {
  isAnalyze,
  type Analyze,
  type Analyses,
  type Analysis,
  type AnalyzedFinding,
  type VerifyRequest,
  type AnalyzeRequest,
  type FindingKey,
  type RecipeRun,
  type VerifyResult,
} from './verify-types.mts';
import { addToGroup } from '../../../shared/lists/lists.mts';

const SURFACED_LABELS = new Set(['simplification']);
const labelsOf = findingLabeler({ areaOf: () => 'other' });

function onlySimplifies(finding: FindingKey) {
  const labels = labelsOf(finding);
  return labels.length > 0 && labels.every((label) => SURFACED_LABELS.has(label));
}

function breakingIn(mode: string) {
  return (tool: string) => COMPILE_TOOLS.includes(tool) || (mode === 'full' && tool === 'tests');
}

function rollbackNote({ id, files }: RecipeRun, reasons: readonly string[]) {
  return `--fix rolled back ${id} (${[...files].join(', ')}): ${reasons.join('; ')}`;
}

async function analysisOf(analyze: Analyze, request: AnalyzeRequest): Promise<Analysis> {
  const { findings, errors = [], unmatched = [] } = await analyze(request);
  return { findings: countFindings(findings), lines: findingLines(findings), errors, unmatched };
}

function skipped(message: string): VerifyResult {
  return { rolledBack: [], leftOut: [], notes: [`--fix could not verify the fixes: ${message}`] };
}

async function bothAnalyses(
  journal: Journal,
  analyze: unknown,
  request: AnalyzeRequest,
): Promise<Analyses> {
  try {
    if (!isAnalyze(analyze)) {
      throw new TypeError('analyze is not a function');
    }
    const after = await analysisOf(analyze, request);
    const before = await withOriginals(journal, request.files, () => analysisOf(analyze, request));
    const errors = [...new Set([...after.errors, ...before.errors])];
    return errors.length > 0 ? { failure: errors.join('; ') } : { after, before };
  } catch (error) {
    return { failure: messageOf(error) };
  }
}

function rollBack(journal: Journal, candidates: readonly RecipeRun[]) {
  const names = new Set(candidates.flatMap((run) => [...run.files]));
  const edited = new Set(restoreFiles(journal, [...names]));
  const rolled = candidates.filter((run) => ![...run.files].some((name) => edited.has(name)));
  const restored = new Set(rolled.flatMap((run) => [...run.files]));
  journal.events = journal.events.filter(({ files }) => !files.every((name) => restored.has(name)));
  return { rolled, kept: candidates.filter((run) => !rolled.includes(run)) };
}

function keptNote({ id, files }: RecipeRun) {
  return `--fix could not roll back ${id} (${[...files].join(', ')}): a file changed while --fix ran, left as is`;
}

function findingLines(findings: readonly AnalyzedFinding[]): Map<string, number[]> {
  const lines = new Map<string, number[]>();
  for (const finding of findings) {
    const line = fieldOf(finding.location, 'line');
    if (finding.classification === 'enforceable' && typeof line === 'number') {
      addToGroup(lines, findingKeyOf(finding), line);
    }
  }
  return lines;
}

type Verdict = {
  readonly journal: Journal;
  readonly runs: readonly RecipeRun[];
  readonly after: Analysis;
  readonly before: Analysis;
  readonly mode: string;
  readonly narrow: boolean;
};

function judged({ journal, runs, after, before, mode, narrow }: Verdict): VerifyResult {
  const judgement = {
    runs,
    before: before.findings,
    after: after.findings,
    breaking: breakingIn(mode),
    surfaced: onlySimplifies,
  };
  const reasons = withSharedFiles(runs, judgeFindings(judgement));
  const candidates = runs.filter(({ key }) => reasons.has(key));
  const blamed = narrow
    ? fixesToLeaveOut(candidates, { ...judgement, journal, lines: after.lines, reasons })
    : [];
  const { rolled, kept } = rollBack(journal, candidates);
  const restored = new Set(rolled.flatMap((run) => [...run.files]));
  const leftOut = blamed.filter(({ path: name }) => restored.has(name));
  const retried = new Set(leftOut.map(({ path: name }) => name));
  return {
    rolledBack: rolled.map((run) => ({
      recipe: run.id,
      whole: run.key === run.id,
      files: [...run.files],
      reasons: textsOf(reasons.get(run.key)),
    })),
    leftOut,
    notes: [
      ...after.unmatched.map((tool) => `--fix could not verify ${tool}: no analyzer reports it`),
      ...rolled
        .filter((run) => ![...run.files].every((name) => retried.has(name)))
        .map((run) => rollbackNote(run, textsOf(reasons.get(run.key)))),
      ...kept.map(keptNote),
    ],
  };
}

export async function verifyFixes({
  journal,
  analyze,
  mode = 'narrow',
  rollback = 'whole-files',
}: VerifyRequest): Promise<VerifyResult> {
  const runs = recipeRuns(journal.events);
  if (runs.length === 0) {
    return { rolledBack: [], leftOut: [], notes: [] };
  }
  const tools = runs.flatMap((run) => run.findings.map(({ tool }) => tool));
  const files = runs.flatMap((run) => [...run.files]);
  const request = { tools: [...new Set(tools)], files: [...new Set(files)], mode };
  const analyses = await bothAnalyses(journal, analyze, request);
  return analyses.failure === undefined
    ? judged({ journal, runs, ...analyses, mode, narrow: rollback === 'bad-fixes' })
    : skipped(analyses.failure);
}
