import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import type { Answer } from './answers/answers.mts';
import type { Weight } from './answers/response.mts';
import { branchAround, type Branch, type Kind } from './branches.mts';
import { fileOf, subtree, type File } from './file-view.mts';
import { candidateOf, fallsThrough, type Candidate } from './way/falls-through.mts';

type MessageId =
  | 'fallsThrough'
  | 'catchFallsThrough'
  | 'callbackFallsThrough'
  | 'rejectionFallsThrough'
  | 'rejectingCatchFallsThrough';
type Last = { readonly branch: Branch; readonly candidate: Candidate };

const STRENGTH: Readonly<Record<Weight, number>> = { plain: 0, success: 1, refusal: 2 };

function stronger(first: Weight, second: Weight): Weight {
  return STRENGTH[first] > STRENGTH[second] ? first : second;
}

function lastOfEachBranch(file: File, candidates: readonly Candidate[]): Last[] {
  const last = new Map<TSESTree.Node, Last>();
  for (const found of candidates) {
    const { place, answer } = found;
    const branch = branchAround(file, place, answer);
    if (branch !== undefined) {
      const known = last.get(branch.arm)?.candidate.answer.weight ?? answer.weight;
      const weight = stronger(known, answer.weight);
      last.set(branch.arm, { branch, candidate: { ...found, answer: { ...answer, weight } } });
    }
  }
  return [...last.values()];
}

function messageIdOf(kind: Kind, { channel }: Answer): MessageId {
  if (kind === 'callback') {
    return 'callbackFallsThrough';
  }
  if (channel === 'rejection') {
    return kind === 'if' ? 'rejectionFallsThrough' : 'rejectingCatchFallsThrough';
  }
  return kind === 'if' ? 'fallsThrough' : 'catchFallsThrough';
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Report a branch, catch or awaited .catch callback that answers a request, calls back or rejects without returning, so work meant for the other runs follows',
    },
    schema: [],
    messages: {
      fallsThrough:
        'This branch hands off the request ({{text}}) but does not return, so the code after the `if` runs too: it can send a second response or do the work the branch meant to refuse. Return after it (`return next();`, `return res.status(400).json(...)`, or a `return;` on the next line), or put the rest in an `else`. An exception fits only when the code after the branch must run for this case too.',
      catchFallsThrough:
        'This `catch` hands off the request ({{text}}) but does not return, so the code after the `try` runs too: it can send a second response or carry on without the result that failed. Return after it (`return next(error);`, `return res.status(500).json(...)`, or a `return;` on the next line), or move the rest into the `try`. An exception fits only when the code after the `try` must run for this case too.',
      callbackFallsThrough:
        'This `.catch` callback hands off the request ({{text}}), but it can only leave itself: the function that awaits it goes on, so it can send a second response or carry on without the result that failed. Use `try` and `catch` and return in the `catch`, or check the result and return. An exception fits only when the code after the call must run for this case too.',
      rejectionFallsThrough:
        'This branch rejects the promise ({{text}}) but does not return, so the code after the `if` runs too: it works with a result that is missing, and an error thrown there no longer reaches the promise. Return after it (`return reject(error);`, or a `return;` on the next line), or put the rest in an `else`. An exception fits only when the code after the branch must run for this case too.',
      rejectingCatchFallsThrough:
        'This `catch` rejects the promise ({{text}}) but does not return, so the code after the `try` runs too: it works with a result that is missing, and an error thrown there no longer reaches the promise. Return after it (`return reject(error);`, or a `return;` on the next line), or move the rest into the `try`. An exception fits only when the code after the `try` must run for this case too.',
    },
  },
  create(context) {
    const file = fileOf(context.sourceCode);
    return {
      Program(program) {
        const found = subtree(program)
          .flatMap((node) => candidateOf(file, node) ?? [])
          .toSorted((first, second) => first.place.range[0] - second.place.range[0]);
        for (const { branch, candidate } of lastOfEachBranch(file, found)) {
          const kind = fallsThrough(file, branch, candidate);
          if (kind !== undefined) {
            const { place, answer } = candidate;
            const messageId = messageIdOf(kind, answer);
            context.report({ node: place, messageId, data: { text: answer.text } });
          }
        }
      },
    };
  },
};
