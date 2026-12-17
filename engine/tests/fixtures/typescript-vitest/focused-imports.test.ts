import { it as spec, suite, bench } from 'vitest';
import * as v from 'vitest';
spec.only('a', () => {});
spec('b', { only: true }, () => {});
suite.only('c', () => {});
bench.only('d', () => {});
v.it.only('e', () => {});
