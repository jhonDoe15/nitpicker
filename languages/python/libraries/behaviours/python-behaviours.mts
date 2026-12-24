import {
  behavioursIn,
  type BehaviourAnswer,
} from '../../../../shared/library-behaviours/library-behaviours.mts';
import { readPythonDependencies } from '../python-dependencies.mts';
import { lockedVersions } from './locked-versions.mts';
import { answerWithin, behaviourSpans, type VersionSpan } from './version-spans.mts';

type PythonBehaviour = {
  readonly library: string;
  readonly spans: readonly VersionSpan[];
  readonly declared: BehaviourAnswer;
};

function agreedAnswer(answers: readonly BehaviourAnswer[]): BehaviourAnswer {
  const [first = 'unknown', ...others] = answers;
  return others.every((answer) => answer === first) ? first : 'unknown';
}

export function pythonBehaviours(projectRoot: string): Record<string, PythonBehaviour> {
  const { dependencies } = readPythonDependencies(projectRoot);
  return Object.fromEntries(
    behavioursIn('pypi').map(({ id, library, versions }) => {
      const spans = behaviourSpans(versions);
      const locked = lockedVersions(projectRoot, library);
      const stated =
        locked.length > 0
          ? locked
          : dependencies
              .filter(({ normalized }) => normalized === library)
              .map((dependency) => dependency.versions);
      const declared = agreedAnswer(stated.map((version) => answerWithin(spans, version)));
      return [id, { library, spans, declared }];
    }),
  );
}
