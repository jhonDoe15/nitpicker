import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import { withTracedLogForging } from './log-forging.mts';

const FILE = 'src/main/java/lab/Api.java';
const SOURCE = [
  'package lab;',
  'public class Api {',
  '    public void find(@RequestParam String name, String tenant) {',
  '        log.info("find " + name);',
  '        log.info("tenant " + tenant);',
  '        log.info("header {}", name);',
  '    }',
  '}',
].join('\n');
const projectWith = useTempProjects('nitpicker-log-forging-');

function project(files: Record<string, string>): string {
  return projectWith({ [FILE]: SOURCE, ...files });
}

function result(line: number, level: string, ruleId = 'CRLF_INJECTION_LOGS'): SarifResult {
  return {
    ruleId,
    level,
    message: { text: 'Log input as a {} argument.' },
    locations: [
      {
        physicalLocation: { artifactLocation: { uri: FILE }, region: { startLine: line } },
        logicalLocations: [{ fullyQualifiedName: 'lab.Api.find(String, String)' }],
      },
    ],
  };
}

function rows(log: SarifLog): [number | undefined, unknown, string | undefined][] {
  return (log.runs?.[0]?.results ?? []).map((entry) => {
    const region = entry.locations?.[0]?.physicalLocation?.region;
    const line: unknown =
      typeof region === 'object' && region !== null ? Reflect.get(region, 'startLine') : undefined;
    return [typeof line === 'number' ? line : undefined, entry['level'], entry.message?.text];
  });
}

const LOG: SarifLog = {
  runs: [
    {
      results: [
        result(4, 'note'),
        result(5, 'note'),
        result(6, 'warning'),
        result(5, 'note', 'OTHER'),
      ],
    },
  ],
};

describe('withTracedLogForging', () => {
  it('raises a note that logs a request parameter, keeps a traced warning and drops untraced notes', () => {
    const traced = withTracedLogForging(LOG, {
      projectRoot: project({}),
      resourceRoots: ['src/main/resources'],
    });

    expect(rows(traced)).toEqual([
      [4, 'warning', 'Log input as a {} argument.'],
      [6, 'warning', 'Log input as a {} argument.'],
      [5, 'note', 'Log input as a {} argument.'],
    ]);
  });

  it('keeps the kept rows as notes and says why when logback writes JSON', () => {
    const root = project({
      'src/main/resources/logback-spring.xml':
        '<configuration><appender><encoder class="net.logstash.logback.encoder.LogstashEncoder"/></appender></configuration>',
    });

    const traced = rows(
      withTracedLogForging(LOG, { projectRoot: root, resourceRoots: ['src/main/resources'] }),
    );

    const json =
      'Log input as a {} argument. This project writes log events through a JSON encoder, which escapes' +
      ' line breaks, so a forged line only shows in an appender that writes plain text.';

    expect(traced).toEqual([
      [4, 'note', json],
      [6, 'note', json],
      [5, 'note', 'Log input as a {} argument.'],
    ]);
  });

  it('treats a configuration that also writes plain text as plain text', () => {
    const root = project({
      'src/main/resources/logback-spring.xml': [
        '<configuration>',
        '<appender name="CONSOLE"><encoder><pattern>%msg%n</pattern></encoder></appender>',
        '<appender name="FILE"><encoder class="net.logstash.logback.encoder.LogstashEncoder"/></appender>',
        '<!-- <encoder class="net.logstash.logback.encoder.LogstashEncoder"/> -->',
        '</configuration>',
      ].join('\n'),
    });

    const traced = rows(
      withTracedLogForging(LOG, { projectRoot: root, resourceRoots: ['src/main/resources'] }),
    );

    expect(traced[0]?.[1]).toBe('warning');
  });

  it('does not read structured logging set in a profile file as JSON', () => {
    const root = project({
      'src/main/resources/application-dev.properties': 'logging.structured.format.console=ecs\n',
    });

    const traced = rows(
      withTracedLogForging(LOG, { projectRoot: root, resourceRoots: ['src/main/resources'] }),
    );

    expect(traced[0]?.[1]).toBe('warning');
  });

  it('reads Spring Boot structured console logging as JSON', () => {
    const root = project({
      'src/main/resources/application.yml':
        'logging:\n  structured:\n    format:\n      console: ecs\n',
    });

    const traced = rows(
      withTracedLogForging(LOG, { projectRoot: root, resourceRoots: ['src/main/resources'] }),
    );

    expect(traced[0]?.[1]).toBe('note');
  });

  it('keeps a note without a name or a readable file out, and a result without a level as a warning', () => {
    const bare: SarifResult = { ruleId: 'CRLF_INJECTION_LOGS' };
    const located = (uri: string, name: string, region?: unknown): SarifResult => ({
      ruleId: 'CRLF_INJECTION_LOGS',
      level: 'note',
      locations: [
        {
          physicalLocation: { artifactLocation: { uri }, region },
          logicalLocations: [{ fullyQualifiedName: name }],
        },
      ],
    });
    const log: SarifLog = {
      runs: [
        {},
        {
          results: [
            bare,
            located(FILE, 'find'),
            located(FILE, 'lab.Api.'),
            located('src/main/java/lab/Missing.java', 'lab.Api.find(String)', { startLine: 4 }),
            located(FILE, 'lab.Api$Inner.find(String)', 4),
            { ruleId: 'CRLF_INJECTION_LOGS', level: 'note', message: { text: 'x' } },
          ],
        },
      ],
    };

    const traced = withTracedLogForging(log, {
      projectRoot: project({ 'src/main/resources/logback.xml': '' }),
      resourceRoots: ['src/main/resources'],
    });

    expect(traced.runs?.[0]).toEqual({ results: [] });
    expect(traced.runs?.[1]?.results).toEqual([
      { ruleId: 'CRLF_INJECTION_LOGS', level: 'warning' },
    ]);
  });

  it('adds the JSON note to a result without a message', () => {
    const root = project({
      'src/main/resources/application.yml':
        'logging:\n  structured:\n    format:\n      console: ecs\n',
    });
    const log: SarifLog = { runs: [{ results: [{ ruleId: 'CRLF_INJECTION_LOGS' }] }] };

    const traced = withTracedLogForging(log, {
      projectRoot: root,
      resourceRoots: ['src/main/resources'],
    });

    expect(traced.runs?.[0]?.results?.[0]?.message?.text).toBe(
      ' This project writes log events through a JSON encoder, which escapes line breaks, so a forged line only' +
        ' shows in an appender that writes plain text.',
    );
  });

  it('reads a log that has no runs as it is', () => {
    const empty: SarifLog = {};

    expect(withTracedLogForging(empty, { projectRoot: '/missing', resourceRoots: [] })).toBe(empty);
  });

  it('drops a statement that logs only numbers and notes one that logs only an exception message', () => {
    const source = [
      'class Api {',
      '    public void save(int page) {',
      '        log.info("page {}", page);',
      '        try {',
      '            store.save(page);',
      '        } catch (StoreException e) {',
      '            log.warn("failed {}", e.getMessage());',
      '        }',
      '    }',
      '}',
    ].join('\n');
    const traced = rows(
      withTracedLogForging(
        { runs: [{ results: [result(3, 'warning'), result(7, 'warning')] }] },
        { projectRoot: project({ [FILE]: source }), resourceRoots: [] },
      ),
    );

    expect(traced).toEqual([
      [
        7,
        'note',
        "Log input as a {} argument. Only a caught exception's text is logged here, which the code that throws it" +
          ' writes. Log the exception as the last argument, not through getMessage().',
      ],
    ]);
  });

  it('leaves a log without the pattern as it is', () => {
    const other: SarifLog = { runs: [{ results: [result(5, 'note', 'OTHER')] }] };

    expect(withTracedLogForging(other, { projectRoot: '/missing', resourceRoots: [] })).toBe(other);
  });
});
