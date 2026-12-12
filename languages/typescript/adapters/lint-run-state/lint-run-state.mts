import path from 'node:path';
import { shareSolverAnswers as untypedShareSolverAnswers } from '../../../../shared/logic/sync/decide-sync.mts';
import {
  SOLVER_ANSWERS_ENVIRONMENT,
  answerStore,
} from '../../../../shared/solver-answers/answer-store.mts';
import type { AnswerStore } from '../../../../shared/logic/typed/solver-types.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import {
  ENGINE_FINDINGS_FILE,
  replayEngineFindingsFrom,
} from '../../../../shared/engine/engine-findings-file.mts';
import {
  SEEDED_TREE_VARIABLE,
  seedTreesFrom,
} from '../../../../shared/project-files/seeded/seeded-trees.mts';

const shareSolverAnswers: (store: AnswerStore) => void = untypedShareSolverAnswers;

function environmentPath(environment: Environment, name: string): string | undefined {
  const value = environment[name];
  return value === undefined || value.length === 0 ? undefined : path.resolve(value);
}

export function shareLintRunState(environment: Environment): void {
  shareSolverAnswers(answerStore(environmentPath(environment, SOLVER_ANSWERS_ENVIRONMENT)));
  replayEngineFindingsFrom(environmentPath(environment, ENGINE_FINDINGS_FILE));
  seedTreesFrom(environmentPath(environment, SEEDED_TREE_VARIABLE));
}
