import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { lazyStartupFacts } from '../startup-only.mts';

const { temporaryRoot } = useGitFixtures();
const FILE = 'src/main/java/quokka/Gear.java';
const MARK = '/*here*/';

function settled(body: string): boolean {
  const root = temporaryRoot('static-writes-');
  const text = `package quokka;\nclass Gear {\n${body}\n}\n`;
  writeFiles(root, { [FILE]: text });
  const line = text.split('\n').findIndex((each) => each.includes(MARK)) + 1;
  return lazyStartupFacts({ projectRoot: root, sourceRoots: ['src/main/java'] })().atStartup(
    FILE,
    line,
  );
}

function written(field: string, value: string, rest = ''): string {
  return `${field}\nvoid load() {\n${MARK} mode = ${value};\n}\n${rest}`;
}

const FLAG = 'private static boolean mode;';
const TEXT = 'private static String mode;';

describe('a static field that instance code sets from the settings', () => {
  it.each([
    [TEXT, 'System.getenv("MODE")'],
    [TEXT, 'System.getProperty("mode", "a=b;c")'],
    [FLAG, 'Boolean.parseBoolean(System.getProperty("mode").trim())'],
    [FLAG, 'Play.configuration.getProperty("mode") != null'],
    ['private static volatile int mode;', 'Integer.parseInt(System.getProperty("mode", "5"))'],
  ])('is settled when every write gives the same value: %s = %s', (field, value) => {
    expect(settled(written(field, value))).toBe(true);
    expect(settled(written(field, value, `void again() { Gear.mode = ${value}; }`))).toBe(true);
  });

  it.each([
    [FLAG, 'true'],
    [TEXT, 'name'],
    [TEXT, 'System.getProperty(key)'],
    [TEXT, 'System.getProperty("mode") + name'],
    [TEXT, 'Other.System.getProperty("mode")'],
    [FLAG, '!mode && System.getenv("A") != null'],
    ['private static String mode = "x";', 'System.getenv("MODE")'],
    ['static String mode;', 'System.getenv("MODE")'],
    ['private static long mode;', 'Long.parseLong(System.getenv("MODE"))'],
    ['@lombok.Setter private static String mode;', 'System.getenv("MODE")'],
    ['private static List<String> mode;', 'List.of(System.getenv("MODE"))'],
  ])('stays reported otherwise: %s = %s', (field, value) => {
    expect(settled(written(field, value))).toBe(false);
  });

  it.each([
    'void again() { mode = System.getenv("OTHER"); }',
    'void again() { Gear.mode = null; }',
    'void again() { mode += "x"; }',
    'void again(String s) { (mode) = s; }',
    'void again(String s) { System.setProperty("MODE", s); load(); }',
  ])('stays reported beside another write: %s', (rest) => {
    expect(settled(written(TEXT, 'System.getenv("MODE")', rest))).toBe(false);
  });
});

const HELD = `static final Gear ONE = new Gear();
static int count;`;
const MADE = `private Gear() {
${MARK} count = 1;
}`;

describe('a static field that a constructor sets', () => {
  it('is settled when only the static initialiser of its class creates it', () => {
    expect(settled(`${HELD}\n${MADE}`)).toBe(true);
    expect(
      settled(`static int count; static Gear one; static { one = new Gear(); }\n${MADE}`),
    ).toBe(true);
  });

  it.each([
    `${HELD}\n${MADE.replace('private ', '')}`,
    `${HELD}\n${MADE}\nstatic Gear make() { return new Gear(); }`,
    `${HELD}\n${MADE}\nstatic final Supplier<Gear> EACH = Gear::new;`,
    `${HELD}\n${MADE}\nstatic final Supplier<Gear> EACH = () -> new Gear();`,
    `${HELD}\n${MADE}\nstatic class Cog extends Gear { }`,
    `${HELD}\n${MADE}\nGear next = new Gear();`,
    `static int count;\n${MADE}`,
    `${HELD}\n@Inject ${MADE}`,
    `${HELD}\n${MADE}\nGear make() { return Gear.class.getDeclaredConstructor().newInstance(); }`,
    `${HELD}\n${MADE.replace('count = 1', 'Other.count = 1')}`,
    `${HELD}\n${MADE.replace('count = 1;', 'pool.execute(() -> { count = 1; });')}`,
  ])('stays reported otherwise: %s', (body) => {
    expect(settled(body)).toBe(false);
  });
});
