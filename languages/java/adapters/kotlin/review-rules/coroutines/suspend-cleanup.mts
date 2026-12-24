import { SUSPEND_CLEANUP_RULE } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import type { FunctionFact, KotlinFile } from '../typed/kotlin-fact-types.mts';
import type { CleanupCall, ImportResolver } from '../typed/kotlin-flow-types.mts';
import type { ReviewFinding, RuleOptions } from '../typed/review-finding-types.mts';
import {
  coroutineType,
  hasMember,
  importResolver,
  isCoroutineExtension,
  coroutineFunction,
} from './coroutine-names.mts';

const BOUNDED =
  'run the release as `withContext(NonCancellable) { withTimeout(5.seconds) { ... } }` so it finishes after cancellation but cannot wait forever, and shield only the release itself, in the scope that opened the resource';
function finallyMessage(call: string): string {
  return `This \`finally\` block calls the suspending \`${call}\`, which throws as soon as the coroutine is cancelled, so the rest of the cleanup is skipped and the resource stays open. Make the release non-suspending (a blocking \`close()\`), or ${BOUNDED}.`;
}
const SUSPEND_CLEANUP_MESSAGES: Record<string, string> = {
  [SUSPEND_CLEANUP_RULE]: `A suspending call in a \`finally\` block, or in a \`catch (CancellationException)\` block, throws as soon as the coroutine is cancelled, so the rest of the cleanup is skipped and the resource stays open. Make the release non-suspending (a blocking \`close()\`), or ${BOUNDED}.`,
};
function catchMessage(call: string): string {
  return `This \`catch (CancellationException)\` block calls the suspending \`${call}\`; when the exception is this coroutine's own cancellation (not a child's or a timeout's), the call throws at once and the rest of the handler is skipped. Rethrow after non-suspending cleanup, or ${BOUNDED}.`;
}
const CANCELLABLE_CONTEXT_TERMS = [
  /^(?:kotlinx\.coroutines\.)?Dispatchers\.\w+(?:\.limitedParallelism\(.*\))?$/u,
  /^CoroutineName\(.*\)$/u,
  /^EmptyCoroutineContext$/u,
];
const CALL_LABEL_LENGTH = 40;

function ownersOf(owner: string | undefined): string[] {
  const parts = owner === undefined ? [] : owner.split('.');
  return ['', ...parts.map((_, index) => parts.slice(0, index + 1).join('.'))];
}

function declaredIn(file: KotlinFile, call: CleanupCall): FunctionFact[] {
  const owners = new Set(ownersOf(call.owner));
  return file.functions.filter(({ name, owner }) => name === call.name && owners.has(owner));
}

function isCancellable(declared: FunctionFact[]): boolean {
  return (
    declared.every(({ modifiers }) => modifiers.includes('suspend')) &&
    !declared.some(({ shielded }) => shielded === true)
  );
}

function memberSuspend(files: KotlinFile[], type: string, name: string): boolean {
  const simple = type.slice(type.lastIndexOf('.') + 1);
  const owners = files.flatMap((candidate) =>
    candidate.classes
      .filter((klass) => klass.name === simple || klass.qualified === type)
      .map((klass) => ({ candidate, klass })),
  );
  const [only, ...others] = owners;
  if (only === undefined || others.length > 0) {
    return false;
  }
  const { candidate, klass } = only;
  const declared = candidate.functions.filter(
    ({ owner, name: declaredName }) => owner === klass.qualified && declaredName === name,
  );
  return declared.length > 0 && isCancellable(declared);
}

function cancellableContext(context: string | undefined): boolean {
  if (context === undefined) {
    return false;
  }
  return context
    .split('+')
    .every((term) => CANCELLABLE_CONTEXT_TERMS.some((pattern) => pattern.test(term.trim())));
}

function isSuspendCall(
  { file, files }: { file: KotlinFile; files: KotlinFile[] },
  resolves: ImportResolver,
  call: CleanupCall,
): boolean {
  if (call.receiver === undefined || call.receiver === 'this') {
    return unqualifiedSuspend(file, resolves, call);
  }
  if (isCoroutineExtension(resolves, call.name)) {
    return true;
  }
  if (call.receiver === 'other' && call.qualifier !== undefined) {
    return coroutineFunction(resolves, call) !== undefined && permitted(call, call.name);
  }
  if (call.receiver === 'other' || call.receiverType === undefined) {
    return false;
  }
  return typedSuspend({ files, resolves }, call.receiverType, call.name);
}

function typedSuspend(
  { files, resolves }: { files: KotlinFile[]; resolves: ImportResolver },
  receiverType: string,
  name: string,
): boolean {
  const type = coroutineType(resolves, receiverType);
  return type === undefined ? memberSuspend(files, receiverType, name) : hasMember(type, name);
}

function unqualifiedSuspend(
  file: KotlinFile,
  resolves: ImportResolver,
  call: CleanupCall,
): boolean {
  if (call.receiver === undefined && call.calleeType?.startsWith('suspend')) {
    return true;
  }
  const declared = declaredIn(file, call);
  if (declared.length > 0) {
    return isCancellable(declared);
  }
  if (file.functions.some(({ name }) => name === call.name)) {
    return false;
  }
  const real = coroutineFunction(resolves, { name: call.name });
  return real !== undefined && permitted(call, real);
}

function permitted(call: CleanupCall, real: string): boolean {
  return real !== 'withContext' || cancellableContext(call.context);
}

function labelOf(call: CleanupCall): string {
  const qualifier = call.qualifier;
  const prefix =
    qualifier !== undefined && qualifier.length <= CALL_LABEL_LENGTH ? `${qualifier}.` : '';
  return `${prefix}${call.name}()`;
}

export function suspendCleanupFindings(
  files: KotlinFile[],
  { finding, declaredIn = files }: RuleOptions,
): ReviewFinding[] {
  return files.flatMap((file) => {
    const resolves = importResolver(file);
    return (file.cleanupCalls ?? [])
      .filter((call) => isSuspendCall({ file, files: declaredIn }, resolves, call))
      .map((call) => {
        const owner = call.owner === undefined ? '' : `${call.owner}.`;
        const inCatch = call.section === 'catch';
        return finding({
          tool: 'kotlin-source',
          rule: SUSPEND_CLEANUP_RULE,
          file: file.file,
          line: call.line,
          symbol: `${owner}${call.function}:${inCatch ? 'catch:' : ''}${call.name}`,
          message: (inCatch ? catchMessage : finallyMessage)(labelOf(call)),
        });
      });
  });
}

export const kotlinSourceRules = { messages: SUSPEND_CLEANUP_MESSAGES };
