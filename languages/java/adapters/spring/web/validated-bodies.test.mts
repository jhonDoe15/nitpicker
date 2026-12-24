import { afterEach, describe, expect, it } from 'vitest';
import { project, removeProjects } from '../__tests__/spring-config-projects.mts';
import { withoutValidatedBodies } from './validated-bodies.mts';

const BODY = 'src/main/java/shop/Toggle.java';
const toggle = `package shop;
import jakarta.validation.constraints.NotNull;
public class Toggle {
  @NotNull
  private Boolean enabled;
  private Boolean optional;
}
`;

function controller(parameter: string): string {
  return `package shop;\nclass Toggles {\n  void set(${parameter}) {}\n}\n`;
}

function kept(files: Readonly<Record<string, string>>, line = 5): number {
  const root = project({ [BODY]: toggle, ...files }, { jpa: false });
  const finding = { tool: 'pmd', rule: 'TriStateBoolean', path: BODY, location: { line } };
  return withoutValidatedBodies([finding], { projectRoot: root, roots: ['src/main/java'] }).length;
}

const CONTROLLER = 'src/main/java/shop/Toggles.java';

afterEach(removeProjects);

describe('tri-state findings on a constrained request body', () => {
  it.each([
    '@Valid @RequestBody Toggle body',
    '@RequestBody(required = true) @Validated final Toggle body',
  ])('drops the finding for %s', (parameter) => {
    expect(kept({ [CONTROLLER]: controller(parameter) })).toBe(0);
  });

  it.each([
    '@RequestBody Toggle body',
    '@Valid @RequestBody List<Toggle> body',
    '@Valid @RequestBody Toggle body, @RequestBody Toggle other',
    '@Valid Toggle body',
  ])('keeps the finding for %s', (parameter) => {
    expect(kept({ [CONTROLLER]: controller(parameter) })).toBe(1);
  });

  it.each([
    ['a sibling record component', 'record Toggle(\n  @NotNull Boolean a,\n  Boolean b) {}', 5],
    ['another class field', 'class Toggle {\n  static class In {}\n  @NotNull Boolean a;\n}', 4],
    ['a method return', 'class Toggle {\n  @NotNull\n  public Boolean a() { return null; }\n}', 4],
  ])('keeps the finding for %s', (_name, declaration, line) => {
    const source = `package shop;\nimport jakarta.validation.constraints.NotNull;\n${declaration}\n`;
    const files = { [CONTROLLER]: controller('@Valid @RequestBody In body'), [BODY]: source };
    expect(kept(files, line)).toBe(1);
  });

  it.each([
    ['@NotNull\n  Boolean enabled;', 0],
    ['@NotNull Boolean enabled = true ;  ', 0],
    ['@NotNull Boolean enabled = Boolean.TRUE\n\n  ;', 0],
    ['@NotNull private final Boolean enabled ; ', 0],
    [`@NotNull Boolean enabled${' '.repeat(20_000)};`, 0],
    [`@NotNull Boolean enabled =${' '.repeat(20_000)}true;`, 0],
    ['@NotNull Boolean enabled = of(true);', 1],
    ['@NotNull Boolean enabled, other;', 1],
    [`@NotNull Boolean enabled${' '.repeat(20_000)}x;`, 1],
  ])('reads the whole field declaration %#', (field, left) => {
    const source = `package shop;\nimport jakarta.validation.constraints.NotNull;\nclass Toggle {\n  ${field}\n}\n`;
    const files = { [CONTROLLER]: controller('@Valid @RequestBody Toggle body'), [BODY]: source };

    expect(kept(files, 4)).toBe(left);
  });

  it.each([
    '@Valid @jakarta.annotation.Nonnull@RequestBody Toggle body',
    '@Valid@RequestBody(required = true)Toggle body',
    `@Valid @RequestBody${' '.repeat(20_000)}Toggle body`,
  ])('reads annotations written without the usual spacing %#', (parameter) => {
    expect(kept({ [CONTROLLER]: controller(parameter) })).toBe(0);
  });

  it('drops the finding for a validated record', () => {
    const source =
      'import jakarta.validation.constraints.NotNull;\nrecord Toggle(@NotNull Boolean a) {}\n';
    const files = { [CONTROLLER]: controller('@Valid @RequestBody Toggle body'), [BODY]: source };
    expect(kept(files, 2)).toBe(0);
  });

  it.each([
    'record Wrapper(Toggle toggle, int size) {}',
    'class Sub extends Toggle {}',
    'class Holder {\n  private Toggle held = null;\n}',
    'class Jobs {\n  @KafkaListener(topics = "t")\n  void on(Toggle toggle) {}\n}',
    'class Forms {\n  @Validated(Create.class) @RequestBody Toggle other;\n}',
  ])('keeps the finding when also used as %s', (use) => {
    const files = { [CONTROLLER]: controller('@Valid @RequestBody Toggle body') };
    expect(kept({ ...files, 'src/main/java/shop/Use.java': `package shop;\n${use}\n` })).toBe(1);
  });

  it('drops the finding when a service takes the validated body on', () => {
    const files = { [CONTROLLER]: controller('@Valid @RequestBody Toggle body') };
    const service = 'package shop;\nclass Jobs {\n  void on(Toggle toggle) {}\n}\n';
    expect(kept({ ...files, 'src/main/java/shop/Jobs.java': service })).toBe(0);
  });

  it('keeps the finding when the class is also built or read without validation', () => {
    const valid = { [CONTROLLER]: controller('@Valid @RequestBody Toggle body') };
    const built = 'package shop;\nclass Jobs {\n  Object make() { return new Toggle(); }\n}\n';
    expect(kept({ ...valid, 'src/main/java/shop/Jobs.java': built })).toBe(1);
    expect(kept(valid, 6)).toBe(1);
    expect(kept({})).toBe(1);
  });

  it('keeps the finding of a record with an optional Boolean, and other rules', () => {
    const source =
      'import jakarta.validation.constraints.NotNull;\nrecord Toggle(@NotNull String a, Boolean b) {}\n';
    const files = { [CONTROLLER]: controller('@Valid @RequestBody Toggle body'), [BODY]: source };
    const other = [{ tool: 'pmd', rule: 'SpringValidRequestBody', path: BODY }];
    const unplaced = [{ tool: 'pmd', rule: 'TriStateBoolean', path: BODY }];
    const projectRoot = project(files, { jpa: false });

    expect(kept(files, 2)).toBe(1);
    expect(kept({ [BODY]: 'class Toggle { Boolean enabled; }' }, 1)).toBe(1);
    expect(withoutValidatedBodies(other, { projectRoot, roots: [] })).toEqual(other);
    expect(withoutValidatedBodies(unplaced, { projectRoot, roots: [] })).toEqual(unplaced);
  });
});
