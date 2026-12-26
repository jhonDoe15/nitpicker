import { CONSEQUENCE, TASK_ALLOWED } from '../../../scan/fan-out/fan-out-messages.mts';
import { UNBOUNDED_FAN_OUT } from '../../../../../catalog/kotlin/rules/source-rule-names.mts';
import type { SpringView } from '../../spring/typed/spring-shapes.mts';
import type {
  FanOutInput,
  FanOutReport,
  FanOutResult,
  Frame,
  ProjectIndex,
  Task,
  MessageWork,
} from './typed/fan-out-types.mts';
import { occurrenceCounter } from '../../../../../../../shared/rules/finding-parts.mts';
import { fanOutReport } from './typed/fan-out-views.mts';
import { springViews } from '../../spring/view/spring-view.mts';
import { reactiveFindingsOf } from './reactive/reactive-fan-out.mts';
import { projectIndex, remoteWork } from './reach.mts';
import { statedShort } from './typed/short-lists.mts';
import { collectionLabel, isFixed, siteOf, starterOf, waitsInside } from './sites.mts';
import { target, workText } from './work-text.mts';

type FanOutText = { starter: string; collection: string; work: MessageWork };

export function fanOutMessage({ starter, collection, work }: FanOutText): string {
  const started = `\`${starter}\` starts ${workText(work)} for every element of \`${collection}\` at once`;
  return `${started}, ${CONSEQUENCE} ${target(work.kind)}'s connections or rate limit. ${TASK_ALLOWED}`;
}

function startedTasks(project: ProjectIndex, view: SpringView): Task[] {
  return view.file.scopes.flatMap((scope) => {
    const starter = starterOf(view, scope);
    const work = starter === undefined ? undefined : remoteWork(project, view, scope);
    return work === undefined || starter === undefined ? [] : [{ scope, starter, work }];
  });
}

type SiteTasks = { site: Frame; tasks: [Task, ...Task[]] };

function sitesOf(project: ProjectIndex, view: SpringView, tasks: Task[]): SiteTasks[] {
  const bySite = new Map<Frame, [Task, ...Task[]]>();
  for (const task of tasks) {
    const site = siteOf(view, task.scope);
    if (site !== undefined) {
      const known = bySite.get(site);
      bySite.set(site, known === undefined ? [task] : [...known, task]);
    }
  }
  const started = new Set(tasks.map(({ scope }) => scope.id));
  return [...bySite]
    .filter(
      ([site]) =>
        !(
          isFixed(view, site) ||
          statedShort(project, view, site) ||
          waitsInside(view, site, started)
        ),
    )
    .map(([site, siteTasks]) => ({ site, tasks: siteTasks }));
}

function findingsOf(project: ProjectIndex, view: SpringView): FanOutReport[] {
  const nextOccurrence = occurrenceCounter();
  return sitesOf(project, view, startedTasks(project, view))
    .toSorted((left, right) => left.site.line - right.site.line)
    .map(({ site, tasks: [first, ...rest] }) => {
      const collection = collectionLabel(site);
      const owner = view.chain(site.id).find(({ k }) => k === 'fun')?.name ?? '';
      const subject = `${owner} ${collection} ${first.starter} ${first.work.helper ?? first.work.call}`;
      return fanOutReport(view, {
        rule: UNBOUNDED_FAN_OUT,
        subject,
        nextOccurrence,
        message: fanOutMessage({ starter: first.starter, collection, work: first.work }),
        line: site.line,
        lines: [first, ...rest].flatMap(({ work }) => work.lines),
      });
    });
}

export function fanOutFindings({
  own,
  projectFiles,
  projectRoot,
  javaRoots,
}: FanOutInput): FanOutResult {
  const project = projectIndex(
    springViews({ files: projectFiles, projectFiles, projectRoot, javaRoots }),
  );
  const reported = springViews({ files: own, projectFiles, projectRoot, javaRoots }).flatMap(
    (view) => [...findingsOf(project, view), ...reactiveFindingsOf(project, view)],
  );
  return {
    findings: reported.map(({ finding }) => finding),
    calls: new Set(
      reported.flatMap(({ finding, lines }) =>
        lines.map((line) => `${finding.path}:${String(line)}`),
      ),
    ),
  };
}
