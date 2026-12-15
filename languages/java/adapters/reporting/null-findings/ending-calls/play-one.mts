// The Play 1.x `play.mvc.Controller` methods that end the request by throwing its result, and the positive
// evidence ending-calls.mts needs before it takes one as an exit: the call sits in a `static void` method
// (how Play 1 actions and helpers are written), and no source of the project uses Play 2's result type.
// Play 2 also has a `play.mvc.Controller`, but there `ok()` and `notFound()` return a `Result`.
import { methodAt, type JavaSource } from '../../source-facts/java-model.mts';
import type { SourceIndex } from '../../source-facts/source-index.mts';

const PLAY_OWNER = 'play.mvc.Controller';
const PLAY_ENDING_CALLS = new Set(
  [
    'badRequest error forbidden notFound notModified ok redirect redirectToStatic render',
    'renderBinary renderHtml renderJSON renderTemplate renderText renderXml todo unauthorized',
  ]
    .join(' ')
    .split(' '),
);
// Every method name the Play 1 `play.mvc.Controller` declares (its interfaces are empty markers), and
// `Object`'s, which every class inherits. A project helper of another name in a class that extends the
// controller cannot be outvoted by an inherited overload.
const PLAY_CONTROLLER_MEMBERS = new Set(
  [
    ...PLAY_ENDING_CALLS,
    'await checkAuthenticity flash getActionAnnotation getControllerAnnotation getControllerClass',
    'getControllerInheritedAnnotation notFoundIfNull parent registerTemplateNameResolver',
    'resolveTemplateName reverse shouldBeCheckedForEnhancement',
    'storeOrRestoreDataStateForContinuations suspend template templateExists',
    'verifyContinuationsEnhancement waitFor',
  ]
    .join(' ')
    .split(' '),
);
const OBJECT_METHODS = new Set(
  'clone equals finalize getClass hashCode notify notifyAll toString wait'.split(' '),
);

/** The method names of a known class outside the sources, or `undefined` when they are unknown. */
function knownMembers(owner: string): ReadonlySet<string> | undefined {
  return owner === PLAY_OWNER ? PLAY_CONTROLLER_MEMBERS : undefined;
}

// Play 2 sources name `play.mvc.Result(s)`, or use a `Result` type under `import play.mvc.*`.
const PLAY_2 = /\bplay\s*\.\s*mvc\s*\.\s*Results?\b/u;
const PLAY_MVC_ALL = /^\s*import\s+play\s*\.\s*mvc\s*\.\s*\*\s*;/mu;
const RESULT_TYPE = /\bResult\s*(?:>|[A-Za-z_$][\w$]*\s*\()/u;
const STATIC = /\bstatic\b/u;
const VOID_METHOD = /\bvoid\s+[A-Za-z_$][\w$]*\s*\(/u;

/** Whether a call to `owner.name` from `place` is a Play 1 controller method that never returns. The
 * project is scanned for Play 2 once, the first time a call needs it. */
export function playOneCalls(
  index: SourceIndex,
): (owner: string, name: string, place: { source: JavaSource; at: number }) => boolean {
  let playTwo: boolean | undefined;
  return (owner, name, place) => {
    const method = methodAt(place.source, place.at);
    if (owner !== PLAY_OWNER || !PLAY_ENDING_CALLS.has(name) || method === undefined) {
      return false;
    }
    playTwo ??= index.files().some((file) => {
      const clean = index.source(file)?.clean ?? '';
      return PLAY_2.test(clean) || (PLAY_MVC_ALL.test(clean) && RESULT_TYPE.test(clean));
    });
    return STATIC.test(method.header) && VOID_METHOD.test(method.header) && !playTwo;
  };
}

/** Whether a superclass outside the sources may declare an overload of `name` that javac picks
 * instead: unless its methods are known; `Object`'s methods are inherited by every class. */
export function outsideOverloads(outside: readonly string[], name: string): boolean {
  const known = outside.map(knownMembers).find((members) => members !== undefined);
  return (
    OBJECT_METHODS.has(name) || (outside.length > 0 && (known === undefined || known.has(name)))
  );
}
