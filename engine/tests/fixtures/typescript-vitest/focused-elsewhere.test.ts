import { it } from 'node:test';
it.only('a', () => {});
const test = { only() {} };
test.only('b');
