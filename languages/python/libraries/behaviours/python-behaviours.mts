import {
  behavioursIn,
  type BehaviourAnswer,
} from '../../../../shared/library-behaviours/library-behaviours.mts';
import { readPythonDependencies } from '../python-dependencies.mts';
import { lockedVersions } from './locked-versions.mts';
import { answerWithin, behaviourSpans } from './version-spans.mts';
import type { VersionSpan } from '../../../../shared/library-behaviours/version-spans.mts';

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
      const range = dependencies
        .filter(({ normalized, versions: stated }) => normalized === library && stated !== '')
        .map((dependency) => dependency.versions)
        .join(',');
      const stated = locked.length > 0 ? locked : [range];
      const declared = agreedAnswer(stated.map((version) => answerWithin(spans, version)));
      return [id, { library, spans, declared }];
    }),
  );
}
