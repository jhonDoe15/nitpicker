import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { readCompleteProjects } from '../test-only/test-only-classes.mts';
import { readUnusedClassFindings } from '../unused-class/unused-classes.mts';
import { wholeBuild } from '../whole-build/whole-build.mts';
import { module, type Pair } from './test-only-modules.mts';

export const SHOP = 'src/main/java/shop';
const APP = 'class App {\n  public static void main(String[] args) {}\n}\n';

export function useShopClasses(prefix: string) {
  const projectWith = useTempProjects(prefix);
  function findingsOf(files: Readonly<Record<string, string>>, main: readonly Pair[]) {
    const sources = Object.entries({ App: APP, ...files }).map(([name, body]): [string, string] => [
      `${SHOP}/${name}.java`,
      `package shop;\n${body}`,
    ]);
    const root = projectWith(Object.fromEntries(sources));
    const declared = ['App', ...Object.keys(files)].map((name) => `shop.${name}`);
    const classes = [...new Set([...declared, ...main.flat()])];
    const projects = [module(root, '', { classes, main, tests: [] })];
    return readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
      projects,
      unseenModules: false,
    });
  }
  return { projectWith, findingsOf };
}
