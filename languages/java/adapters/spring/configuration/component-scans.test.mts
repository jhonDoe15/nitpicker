import { expect, it } from 'vitest';
import { withoutLocalAutoScans } from './component-scans.mts';

const finding = {
  tool: 'pmd',
  rule: 'SpringNoComponentScan',
  path: 'Config.java',
  location: { line: 2 },
};
function review(header: string) {
  return withoutLocalAutoScans(
    [finding],
    () => `package org.example.lib;\n${header} class Config {}`,
  );
}

it.each([
  '',
  '("org.example.lib")',
  '(value="org.example.lib.repo")',
  '(basePackages = { "org.example.lib",\n "org.example.lib.beans" })',
])('allows an auto-configuration to scan its own packages with %s', (args) => {
  expect(review(`@ComponentScan${args}\n@AutoConfiguration`)).toEqual([]);
});

it.each([
  '@ComponentScan("org.example.library") @AutoConfiguration',
  '@ComponentScan({"org.example.lib","org.other"}) @AutoConfiguration',
  '@ComponentScan(PACKAGE) @AutoConfiguration',
  '@ComponentScan(basePackageClasses=Other.class) @AutoConfiguration',
  '@ComponentScan @AutoConfiguration @SpringBootApplication',
  '@ComponentScan /* @AutoConfiguration */',
  '@ComponentScan class Other {} @AutoConfiguration',
])('retains %s', (header) => {
  expect(review(header)).toEqual([finding]);
});
