import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import type { SarifLog } from '../../jpa/jpa-types.mts';
import { withoutIdleSecurity } from './security-decisions.mts';

const FILE = 'src/main/java/lab/Exports.java';
const SOURCE = `package lab;
class Exports {
  private static Integer poolSize;
  private static Mode mode;
  private static List<String> names;
  private static Client client;

  boolean csv(String format) {
    return format.equalsIgnoreCase("csv"); // idle
  }

  String label(Mode shown) {
    return shown.name().toLowerCase(Locale.ROOT); // idle
  }

  boolean mime(String type) {
    return "application/json".equalsIgnoreCase(type); // idle
  }

  boolean either(String format, String other) {
    return format.equalsIgnoreCase(other); // kept
  }

  boolean named(String who) {
    return who.equalsIgnoreCase("SUPERVISOR"); // kept
  }

  boolean constant(String sent) {
    return sent.equalsIgnoreCase(EXPECTED); // kept
  }

  boolean record(Row row) {
    return ok.contains(row.name().toLowerCase(Locale.ROOT)); // kept
  }

  boolean isAuthorized(String kind) {
    return kind.equalsIgnoreCase("csv"); // kept
  }

  boolean report(String header) {
    var allowed = lookup();
    return header.equalsIgnoreCase("json"); // kept
  }

  boolean first(String[] parts) {
    return parts[0].equalsIgnoreCase("csv"); // idle
  }

  boolean fast(String sent) {
    return Mode.FAST.name().equalsIgnoreCase(sent); // idle
  }

  private static final boolean CSV = "csv".equalsIgnoreCase(FORMAT); // kept

  void load(Environment env) {
    if (poolSize == null) {
      poolSize = 4; // lazy
    }
    if (poolSize == null) {
      poolSize   =   4   ; // lazy
    }
    if (poolSize == null) {
      poolSize = Integer.valueOf(Integer.parseInt(env.getProperty("pool.size"))); // lazy
    }
    if (poolSize == null) {
      poolSize = Integer.valueOf(Registry.parseAndRegister("pool")); // shared
    }
    if (poolSize == null) {
      poolSize = Registry.valueOf(env.getProperty("pool.size")); // shared
    }
    if (poolSize == null) {
      poolSize = ; // shared
    }
    if (poolSize == null) {
      poolSize = Integer.valueOf(env.getProperty("pool.size")); // lazy
    }
    if (poolSize == null) {
      poolSize = Integer.valueOf(env.getString("pool.size")); // shared
    }
  }

  void start(Settings config, Registry registry) {
    if (poolSize == null) {
      poolSize = Integer.parseInt(config.get("pool.size", "4")); // lazy
    }
    if (mode == null) {
      mode = Mode.valueOf(System.getProperty("mode", "FAST")); // lazy
    }
    if (names == null) {
      names = config.getList("names"); // shared
    }
    if (client == null) {
      client = new Client(registry); // shared
    }
    if (poolSize == null) {
      poolSize = registry.next("pool"); // shared
    }
    if (poolSize == null) {
      poolSize = config.getOrCreateId("pool"); // shared
    }
    if (poolSize == null) {
      poolSize = Registry.parseAndRegister("pool"); // shared
    }
  }

  enum Mode {
    FAST
  }
}
`;
const projectWith = useTempProjects('nitpicker-security-decisions-');

function linesMarked(mark: string): number[] {
  return SOURCE.split('\n').flatMap((line, index) => (line.endsWith(mark) ? [index + 1] : []));
}

function logOf(rule: string, lines: readonly number[], uri = FILE): SarifLog {
  return {
    runs: [
      {
        results: lines.map((line) => ({
          ruleId: rule,
          locations: [
            {
              physicalLocation: { artifactLocation: { uri }, region: { startLine: line } },
            },
          ],
        })),
      },
    ],
  };
}

function keptLines(
  rule: string,
  lines: readonly number[],
  compiler?: unknown,
  uri = FILE,
): unknown[] {
  const projectRoot = projectWith({ [FILE]: SOURCE });
  const log = withoutIdleSecurity(logOf(rule, lines, uri), {
    projectRoot,
    sourceRoots: ['src/main/java'],
    compiler,
  });
  return (log.runs?.[0]?.results ?? []).map((result) =>
    fieldOf(result.locations?.[0]?.physicalLocation?.region, 'startLine'),
  );
}

describe('withoutIdleSecurity', () => {
  it('keeps case folding only where something may be decided on it', () => {
    const lines = [...linesMarked('// idle'), ...linesMarked('// kept')];

    expect(keptLines('IMPROPER_UNICODE', lines)).toEqual(linesMarked('// kept'));
  });

  it('drops a lazy immutable value read from configuration and keeps the rest', () => {
    const lines = [...linesMarked('// lazy'), ...linesMarked('// shared')];

    expect(keptLines('LI_LAZY_INIT_STATIC', lines)).toEqual(linesMarked('// shared'));
  });

  it.each([
    [{ release: '17' }, []],
    [{ source: '21', target: '21' }, []],
    [{ release: '11' }, [9]],
    [{ target: '1.8' }, [9]],
    [{ source: '8', compilerArgs: ['--release', '21'] }, []],
    [undefined, [9]],
  ])('advises a security manager for %j only below Java 17', (compiler, kept) => {
    expect(keptLines('DP_DO_INSIDE_DO_PRIVILEGED', [9], compiler)).toEqual(kept);
  });

  it('keeps other rules and rows it cannot read', () => {
    expect(keptLines('SQL_INJECTION_JDBC', [9])).toEqual([9]);
    expect(keptLines('IMPROPER_UNICODE', [900])).toEqual([900]);
    expect(keptLines('LI_LAZY_INIT_STATIC', [900])).toEqual([900]);
  });

  it.each(['src/main/java/lab/Gone.java', 'target/classes/lab/Exports.class'])(
    'keeps a row whose source it cannot read: %s',
    (uri) => {
      expect(keptLines('IMPROPER_UNICODE', [9], undefined, uri)).toEqual([9]);
      expect(keptLines('LI_LAZY_INIT_STATIC', [9], undefined, uri)).toEqual([9]);
    },
  );
});
