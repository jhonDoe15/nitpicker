import { TIMER_NOT_STOPPED_ON_CLOSE } from '../../../../../catalog/kotlin/rules/source-rule-names.mts';
import { escapeRegExp } from '../../../../../../../shared/paths/glob.mts';
import { type ClassScope, closeHandles, scopesOf } from '../scopes/class-scopes.mts';
import type { Member, Property } from '../scopes/kotlin-scopes.mts';
import type { Ruled, Scanned } from '../../typed/scan-shapes.mts';

const ANNOTATION_LOOKBEHIND = 200;
const MESSAGES = {
  [TIMER_NOT_STOPPED_ON_CLOSE]:
    'This scheduler or timer is created by a class that has a close function, but close never shuts it down, so its scheduled tasks keep running and its thread keeps the JVM alive after close. Call `shutdown()` (then `awaitTermination`) on the executor, or `cancel()` on the Timer, in close. An exception fits only when the scheduler is shared and owned elsewhere.',
};
const TIMER_CREATION =
  /=\s*(?:Executors\s*\.\s*new\w*Scheduled\w*\s*\(|(?:java\.util\.)?Timer\s*\(|fixedRateTimer\s*\(|timer\s*\()/;
const RELEASING = /\b(?:shutdown\w*|close|cancel|purge|awaitTermination)\b/;
const MANAGED = /@(?:Component|Service|Repository|Configuration|Controller|RestController)\b/;

const LATE_TIMER = /\bvar\b[^\n]*:\s*(?:java\.util\.)?(?:ScheduledExecutorService|Timer)\b/;

function createsTimer(code: string, scope: ClassScope, property: Property): boolean {
  if (TIMER_CREATION.test(property.text)) {
    return true;
  }
  if (!LATE_TIMER.test(property.text)) {
    return false;
  }
  const body = code.slice(scope.body.open, scope.body.end);
  return new RegExp(String.raw`\b${escapeRegExp(property.name)}\s*${TIMER_CREATION.source}`).test(
    body,
  );
}

function managedBean(code: string, scope: Member): boolean {
  const before = code.slice(Math.max(0, scope.offset - ANNOTATION_LOOKBEHIND), scope.offset);
  return MANAGED.test(before.slice(before.lastIndexOf('\n\n') + 1));
}

export function timerNotStoppedOnClose(scanned: Scanned): Ruled[] {
  const { code } = scanned;
  return scopesOf(code)
    .filter((scope) => scope.closers.length > 0 && !managedBean(code, scope.body))
    .flatMap((scope) =>
      scope.properties
        .filter(
          (property) =>
            createsTimer(code, scope, property) && !closeHandles(scope, property.name, RELEASING),
        )
        .map((property) => ({ rule: TIMER_NOT_STOPPED_ON_CLOSE, offset: property.offset })),
    );
}

export const kotlinSourceRules = { messages: MESSAGES, main: [timerNotStoppedOnClose] };
