import { answerAhead, forgetAnswersAhead, isNoting, noteQuestions } from '../decide-sync.mts';
import { isDecided } from '../ahead-answers.mts';
import { engineAnswers } from '../engine-answers.mts';
import type { AnswerQuestions } from '../../typed/solver-types.mts';

function answerRounds(run: () => unknown, answer: AnswerQuestions): void {
  const rounds = [noteQuestions(run, { keepSettled: true })];
  for (const questions of rounds) {
    const results = questions.length === 0 ? [] : answer(questions.map(([, request]) => request));
    answerAhead(questions.map(([id], index) => [id, results[index]]));
    if (results.some(isDecided)) {
      rounds.push(noteQuestions(run, { keepSettled: false }));
    }
  }
}

/**
 * Notes the questions `run` asks and answers them in one batch, again and again until an answer leads to no
 * new question, and then runs it once with those answers.
 */
export function decidedAhead<Result>(
  run: () => Result,
  answer: AnswerQuestions = engineAnswers,
): Result {
  if (isNoting()) {
    return run();
  }
  try {
    answerRounds(run, answer);
    return run();
  } finally {
    forgetAnswersAhead();
  }
}
