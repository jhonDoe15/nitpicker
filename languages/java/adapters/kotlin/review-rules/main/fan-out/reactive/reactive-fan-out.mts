import { UNBOUNDED_REACTIVE_FAN_OUT } from '../../../../../../catalog/kotlin/rules/source-rule-names.mts';
import type { SpringView } from '../../../spring/typed/spring-shapes.mts';
import type { FanOutReport, MessageWork, ProjectIndex, Work } from '../typed/fan-out-types.mts';
import { EXCEPTION, OPERATOR_ALLOWED } from '../../../../scan/fan-out/fan-out-messages.mts';
import { occurrenceCounter } from '../../../../../../../../shared/rules/finding-parts.mts';
import { fanOutReport } from '../typed/fan-out-views.mts';
import { referenceWork, remoteWork } from '../reach.mts';
import { target, workText } from '../work-text.mts';
import { reactiveSites, workerOf } from './reactive-sites.mts';
import type { Worker } from './reactive-sites.mts';

const MAX_LABEL = 50;

function amount(limit: number | undefined): string {
  return limit === undefined
    ? ' at once'
    : `, up to ${String(limit)} at once (Reactor's default concurrency)`;
}

function label(text: string): string {
  const flat = text.trim().replaceAll(/\s+/gu, ' ');
  return flat.length <= MAX_LABEL ? flat : 'the collection';
}

type MessageInput = {
  form: keyof typeof OPERATOR_ALLOWED;
  operator: string;
  collection: string;
  limit?: number | undefined;
  work: MessageWork;
};

export function reactiveFanOutMessage({
  form,
  operator,
  collection,
  limit,
  work,
}: MessageInput): string {
  const subscribed = `\`${operator}\` subscribes to ${workText(work)} for every element of \`${collection}\`${amount(limit)}`;
  return `${subscribed}, so a large collection exhausts the ${target(work.kind)}'s connections or rate limit. ${OPERATOR_ALLOWED[form]} ${EXCEPTION}`;
}

function workOf(
  project: ProjectIndex,
  view: SpringView,
  worker: Worker | undefined,
): Work | undefined {
  if (worker === undefined) {
    return undefined;
  }
  return 'scope' in worker
    ? remoteWork(project, view, worker.scope)
    : referenceWork(project, view, worker.reference);
}

export function reactiveFindingsOf(project: ProjectIndex, view: SpringView): FanOutReport[] {
  const nextOccurrence = occurrenceCounter();
  return reactiveSites(view)
    .flatMap((site) => {
      const work = workOf(project, view, workerOf(view, site.invocation));
      return work === undefined ? [] : [{ site, work }];
    })
    .toSorted((left, right) => left.site.line - right.site.line)
    .map(({ site, work }) => {
      const collection = label(site.collection);
      const owner = view.chain(site.scope).find(({ k }) => k === 'fun')?.name ?? '';
      const subject = `${owner} ${collection} ${site.operator} ${work.helper ?? work.call}`;
      return fanOutReport(view, {
        rule: UNBOUNDED_REACTIVE_FAN_OUT,
        subject,
        nextOccurrence,
        message: reactiveFanOutMessage({ ...site, collection, work }),
        line: site.line,
        lines: work.lines,
      });
    });
}
