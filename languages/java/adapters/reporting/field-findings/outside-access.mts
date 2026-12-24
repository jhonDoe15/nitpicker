import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { boundTypes, classesByName } from '../null-findings/bound-types.mts';
import { viewOf } from '../source-facts/finding-view.mts';
import type { JavaClass, JavaSource } from '../source-facts/java-model.mts';
import { sourceIndex, type IndexRoots, type SourceIndex } from '../source-facts/source-index.mts';
import { distinctEntries } from './entry-sets.mts';
import { serialisedTypes } from './serialised-types.mts';

const UNREAD = 'URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD';
const UNWRITTEN = 'UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD';
const ENTRY_SETS = 'DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS';

export type OutsideAccess = IndexRoots & { readonly published: boolean };

type Facts = {
  readonly index: SourceIndex;
  readonly published: boolean;
  readonly serialised: () => ReadonlySet<string>;
};

function declaredPublic(source: JavaSource, found: JavaClass): boolean {
  const before = source.clean.slice(0, found.start);
  const from = Math.max(...[';', '{', '}'].map((end) => before.lastIndexOf(end)));
  return /\bpublic\b/u.test(before.slice(from + 1));
}

/** Whether the class of a binary name such as `p.Outer$Inner`, and each class around it, is public. */
function publicClass(index: SourceIndex, binary: string): boolean {
  const [top = '', ...nested] = binary.split('$');
  const wanted = `${top.replaceAll('.', '/')}.java`;
  const file = index.files().find((found) => found === wanted || found.endsWith(`/${wanted}`));
  const source = file === undefined ? undefined : index.source(file);
  return [top.slice(top.lastIndexOf('.') + 1), ...nested].every((name) => {
    const found = source?.classes.find((candidate) => candidate.name === name);
    return source !== undefined && found !== undefined && declaredPublic(source, found);
  });
}

function factsOf({ published, ...roots }: OutsideAccess): Facts {
  const index = sourceIndex(roots);
  let serialised: ReadonlySet<string> | undefined;
  return {
    index,
    published,
    serialised: () => {
      if (serialised === undefined) {
        const byName = classesByName(index);
        const bound = boundTypes(index, byName, serialisedTypes(index));
        serialised = new Set([...bound].filter((name) => byName.get(name)?.length === 1));
      }
      return serialised;
    },
  };
}

/** A public or protected field a consumer of a published library, or a JSON library, may read or
 * write. An unwritten field of a bound type is left to `withoutBoundFields`. */
function reachedOutside(result: unknown, facts: Facts): boolean {
  const rule = textOf(fieldOf(result, 'ruleId'));
  if (rule !== UNREAD && rule !== UNWRITTEN) {
    return false;
  }
  const dotted = textOf(listOf(fieldOf(fieldOf(result, 'message'), 'arguments'))[0]);
  const binary = dotted.slice(0, dotted.lastIndexOf('.'));
  const owner = binary.slice(Math.max(binary.lastIndexOf('.'), binary.lastIndexOf('$')) + 1);
  return (
    (rule === UNREAD && facts.serialised().has(owner)) ||
    (facts.published && publicClass(facts.index, binary))
  );
}

function dropped(result: unknown, facts: Facts): boolean {
  if (textOf(fieldOf(result, 'ruleId')) === ENTRY_SETS) {
    return distinctEntries(viewOf(result), facts.index);
  }
  return reachedOutside(result, facts);
}

export function withoutOutsideAccess(log: unknown, access: OutsideAccess): unknown {
  let facts: Facts | undefined;
  return {
    ...fieldsOf(log),
    runs: listOf(fieldOf(log, 'runs')).map((run) => ({
      ...fieldsOf(run),
      results: listOf(fieldOf(run, 'results')).filter(
        (result) => !dropped(result, (facts ??= factsOf(access))),
      ),
    })),
  };
}
