import type { PresetId } from '../../languages/presets.mts';

export const SLOW_TEST_FIXES: Readonly<Record<Exclude<PresetId, 'javascript' | 'kotlin'>, string>> =
  {
    java: 'Remove Thread.sleep and other waits, start a smaller Spring context or a test slice{move}',
    typescript:
      'Remove fixed sleeps and real timers (use fake timers) and mock network, database and disk access{move}',
    python:
      'Remove time.sleep and other waits (patch the clock) and fake network, database and disk access{move}',
    go: 'Remove time.Sleep and other waits (inject the clock, or wait on a channel or sync.WaitGroup) and fake network, database and disk access with an interface or httptest{move}',
    rust: 'Remove std::thread::sleep and other waits (inject the clock, or wait on a channel) and fake network, database and disk access behind a trait{move}',
  };

export function slowTestFix(language: string): string | undefined {
  return Object.entries(SLOW_TEST_FIXES).find(([name]) => name === language)?.[1];
}

export const SLOW_TEST_MOVES: Readonly<Record<string, string>> = {
  typescript:
    ', or move it to an integration test (an integration or e2e folder under the test roots, ' +
    'or *.integration.test.*) if it is one',
  pytest:
    ', or move it to an integration test (an integration or e2e folder, ' +
    'or an integration or e2e marker registered in the pytest config) if it is one',
  unittest: ', or move it to an integration test (an integration or e2e folder) if it is one',
  go:
    ', or move it to an integration test (an integration or e2e folder, a *_integration_test.go file, ' +
    'an integration or e2e build tag, or a first statement if testing.Short() { t.Skip(...) }) if it is one',
  rust: ', or move it to an integration test (a file under tests/, which Cargo builds as its own crate) if it is one',
};
