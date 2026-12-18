import tseslint from 'typescript-eslint';
import { configuredRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noSilentCatch } from '../no-silent-catch.mts';

const ruleTester = configuredRuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module', parser: tseslint.parser },
});

const filename = '/repo/src/main/feature.ts';

ruleTester.run('no-silent-catch', noSilentCatch, {
  valid: [
    'export default function () { try { execute(); } catch (error) { throw error; } }',
    'export default class { run() { try { execute(); } catch (error) { throw error; } } }',
    "try { execute(); } catch (error) { fail(new errors['HttpError']('failed', { cause: error })); }",
    "try { execute(); } catch (error) { return handlers['failure'](error); }",
    [
      'try { execute(); } catch ({ message, ...rest }) {',
      'const [, second = 1, ...others] = list; const { kind = 2 } = rest;',
      '[first, last] = pair; record(message, second, others, kind); }',
    ].join(' '),
    'export function isValidUrl(value: string): boolean { try { new URL(value); return true; } catch { return false; } }',
    'export async function isAlive() { try { await ping(); } catch { return false; } return status === 200; }',
    'export const isJson = (text: string) => { try { JSON.parse(text); return !!text; } catch { return false; } };',
    'function save() { try { write(); } catch { setFailed(true); } }',
    'function save() { try { write(); } catch { setSaveError(true); } }',
    'class Form { save() { try { write(); } catch { this.setState({ failed: true }); } } }',
    "function save() { try { write(); } catch { toast.error('Could not save'); } }",
    "function save() { try { write(); } catch { addToast({ title: 'Could not save' }); } }",
    "function save() { try { write(); } catch { dispatch({ type: 'save-failed' }); } }",
    "function save() { try { write(); } catch { store.dispatch(['save', 'failed']); } }",
    "function save() { try { write(); } catch { ui.notify('Could not save'); } }",
    'function save() { try { write(); } catch { showError(); } }',
    'class Form { save() { try { write(); } catch { this.setState({ error }); } } }',
  ].map((code) => ({ filename, code })),
  invalid: [
    {
      filename,
      code: 'try { execute(); } catch (error) { return; }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename,
      code: 'try { execute(); } catch (error) { [first, last] = pair; }',
      errors: [{ messageId: 'silent' }],
    },
    ...[
      'export function read() { try { return load(); } catch { return undefined; } }',
      'export function read() { try { return load(); } catch { return false; } }',
      'export function has() { try { return load().ok; } catch { return false; } }',
      'export function has() { try { check(); } catch { return false; } }',
      "export function read() { try { load(); } catch (e) { console.log('x'); } }",
      'function save() { try { write(); } catch { setLoading(false); } }',
      "function save() { try { write(); } catch { res.setHeader('x', '1'); } }",
      'class Form { save() { try { write(); } catch { this.setState({ loading: false }); } } }',
      "function save() { try { write(); } catch { setStatus('idle'); } }",
      "function save() { try { write(); } catch { dispatch({ type: 'reset' }); } }",
      'function save() { try { write(); } catch { retry()(); } }',
      'function save() { try { write(); } catch { handlers[key](); } }',
      'function save() { try { write(); } catch { this.setState(); } }',
      "function save() { try { write(); } catch { store.dispatch({ type: 'reset' }); } }",
      'export function has() { if (x) { return; } try { check(); } catch { return false; } return true; }',
      'export function has() { try { check(); } catch { return false; } return load() && ready; }',
      'class Form { save() { try { write(); } catch { this.setState({ isValid: true }); } } }',
    ].map((code) => ({ filename, code, errors: [{ messageId: 'silent' as const }] })),
  ],
});
