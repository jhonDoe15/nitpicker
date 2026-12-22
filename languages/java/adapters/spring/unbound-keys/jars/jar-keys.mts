import { classpathAnnotations } from '../../../../builds/jar-annotations/classpath-annotations.mts';
import { relaxedKeys } from '../source-keys.mts';
import type { ReferenceKeys } from '../../typed/unbound-types.mts';

const PLACEHOLDER = /\$\{([^}:]+)/gu;

export function jarReferenceKeys(classpath: readonly string[]): ReferenceKeys {
  const { conditions, values, prefixes } = classpathAnnotations(classpath);
  return {
    exact: relaxedKeys([
      ...conditions.flatMap(([prefix, names]) =>
        names.map((name) => (prefix === '' ? name : `${prefix.replace(/\.$/u, '')}.${name}`)),
      ),
      ...values.flatMap((value) => [...value.matchAll(PLACEHOLDER)].map(([, key = '']) => key)),
    ]),
    open: relaxedKeys(prefixes),
    presence: [],
  };
}

export function withJarKeys(references: ReferenceKeys, jar: ReferenceKeys): ReferenceKeys {
  return {
    exact: [...references.exact, ...jar.exact],
    open: [...references.open, ...jar.open],
    presence: references.presence,
  };
}
