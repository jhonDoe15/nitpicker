import test from 'node:test';
import { describe as suite } from 'node:test';
import { it } from 'mocha';
const nodeTest = require('node:test');
const { it: jestIt } = require('@jest/globals');

test.only('default import', () => {});
suite.only('named import', () => {});
nodeTest.only('whole require', () => {});
it.only('mocha import', () => {});
jestIt.only('jest import', () => {});
