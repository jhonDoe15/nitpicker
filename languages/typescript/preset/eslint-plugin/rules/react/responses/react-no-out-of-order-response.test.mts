import { createReactRuleTester, filename } from '../test-support/tester.mts';
import { rule } from './react-no-out-of-order-response.mts';

const tester = createReactRuleTester();

function field(body: string, attributes = 'onChange={(e) => search(e.target.value)}') {
  return `import { useCallback, useRef, useState } from 'react';
import axios from 'axios';
let newest = 0;
const MOST = 50;
const requests = { last: 0 };
export function Field({ kind, onPick }) {
  const [found, setFound] = useState([]);
  const [text, setText] = useState('');
  const [loading, setLoading] = useState(false);
  const last = useRef(0);
  ${body}
  return <Input value={text} ${attributes} />;
}`;
}

const SEARCH = `const search = async (q) => {
  const res = await fetch('/api/find?q=' + q);
  setFound(await res.json());
};`;

function searching(before: string, after: string) {
  return `const search = async (q) => {
    ${before}
    const res = await fetch('/api/find?q=' + q);
    const rows = await res.json();
    ${after}
  };`;
}

function valid(body: string, attributes?: string) {
  return { filename, code: field(body, attributes) };
}

function invalid(
  body: string,
  attributes?: string,
  { reader = 'fetch', setter = 'setFound' } = {},
) {
  return {
    filename,
    code: field(body, attributes),
    errors: [{ messageId: 'outOfOrder' as const, data: { reader, setter } }],
  };
}

tester.run('react-no-out-of-order-response', rule, {
  valid: [
    valid(searching('', 'if (useStore.getState().query !== q) return; setFound(rows);')),
    valid(searching('', "if (document.querySelector('#q').value !== q) return; setFound(rows);")),
    valid(
      searching('const id = ++requests.last;', 'if (id !== requests.last) return; setFound(rows);'),
    ),
    valid(searching('', "const now = kind.read('q'); if (now !== q) return; setFound(rows);")),
    valid(searching('', 'setFound(rows); setText(q);')),
    valid(searching('', 'const next = { q, rows }; setFound(next);')),
    valid(searching('', 'setFound(res.ok);')),
    valid(searching('if (newest > 0) return; newest += 1;', 'setFound(rows); newest = 0;')),
    valid(searching('await turn;', 'setFound(rows);')),
    valid(`const isShown = found.query === text; ${SEARCH}`),
    valid(SEARCH, 'editable={!loading} onChangeText={search}'),
    valid(SEARCH, 'debounce={300} onChange={(e) => search(e.target.value)}'),
    valid(SEARCH, "onKeyUp={(e) => { if (e.key === 'Enter') search(e.currentTarget.value); }}"),
    valid(SEARCH, "onChange={(e) => { if (kind !== 'loading') search(e.target.value); }}"),
    valid(`if (loading) return null; ${SEARCH}`),
    valid(`const findWords = async (q) => (await fetch('/api/find?q=' + q)).json();
      const search = async (q) => { setFound({ q, rows: await findWords(q) }); };`),
    valid(`const findWords = async (q) => (await fetch('/api/find?q=' + q)).json();
      const search = async (q) => { setFound(await only(findWords(q))); };`),
    valid(`const findWords = async (q) => {
        const id = ++newest;
        const res = await fetch('/api/find?q=' + q);
        return id === newest ? res.json() : null;
      };
      const search = async (q) => { const rows = await findWords(q); if (rows) setFound(rows); };`),
    valid(`const [fetch] = useLazyQuery();
      const search = async (q) => { setFound(await fetch('/api/find?q=' + q)); };`),
    valid("const search = async (q) => { setFound(await cache.get('words/' + q)); };"),
    valid(`const search = async (q) => {
      const res = await fetch('/api/find?q=' + q, options(q));
      setFound(await res.json());
    };`),
    valid(searching('const id = ++last.current;', 'if (id === last.current) setFound(rows);')),
    valid(searching('const id = ++newest;', 'if (id !== newest) return; setFound(rows);')),
    valid(searching('', 'if (isLatest(q)) setFound(rows);')),
    valid(searching('', 'if (kind.isOpen) setFound(rows);')),
    valid(searching('if (loading) return;', 'setFound(rows);')),
    valid(searching('', 'setFound({ q, rows });')),
    valid(searching('', 'setFound((current) => merge(current, rows));')),
    valid(searching('', 'onPick(rows);')),
    valid(searching('', 'setLoading(false);')),
    valid(SEARCH, 'disabled={loading} onChange={(e) => search(e.target.value)}'),
    valid(SEARCH, 'onBlur={(e) => search(e.target.value)}'),
    valid(SEARCH, 'onChange={(e) => { if (!loading) search(e.target.value); }}'),
    valid(SEARCH, 'onChange={(e) => { setTimeout(() => search(e.target.value), 300); }}'),
    valid(SEARCH, 'onChange={() => search(text)}'),
    valid(`const search = useDebounce(async (q) => {
      setFound(await (await fetch('/api/find?q=' + q)).json());
    }, 300);`),
    valid(
      `const save = async (q) => {
        const res = await fetch('/api/rows', { method: 'POST', body: q });
        setFound(await res.json());
      };`,
      'onChange={(e) => save(e.target.value)}',
    ),
    valid(`const search = async (q) => {
      const res = await fetch('/api/find?q=' + q, { signal: renew() });
      setFound(await res.json());
    };`),
    valid('const search = async (q) => { setFound(await findWord(q)); };'),
    valid(`const findWord = async (q) => words.filter((word) => word.startsWith(q));
      const search = async (q) => { setFound(await findWord(q)); };`),
    valid('const search = async (q) => { setFound(await words.get(q)); };'),
    valid(
      `const read = async (e) => {
        const res = await fetch('/api/sign?name=' + e.target.files[0].name);
        setFound(await res.json());
      };`,
      'onChange={read}',
    ),
  ],
  invalid: [
    invalid(searching('', 'if (rows.length <= MOST) setFound(rows);')),
    invalid(searching('', 'const isWord = Array.isArray(rows); if (isWord) setFound(rows);')),
    invalid(searching('', 'if (text) setFound(rows);')),
    invalid(SEARCH, 'editable={true} onChangeText={search}'),
    invalid(
      `const search = async (q) => {
      let data;
      ({ data } = await axios.get('/api/find', { params: { q } }));
      setFound(data);
    };`,
      undefined,
      { reader: 'get' },
    ),
    invalid(`const search = async (q) => {
      const [words] = await Promise.all([fetch('/api/find?q=' + q), fetch('/api/kinds')]);
      setFound(words);
    };`),
    invalid(SEARCH),
    invalid(SEARCH, 'onChangeText={search}'),
    invalid(searching('if (!q) return;', 'if (rows.length > 0) setFound(rows);')),
    invalid(searching('setLoading(true);', "if (kind === 'word') setFound(rows);")),
    invalid(searching('', 'const names = rows.map((row) => row.name); setFound(names);')),
    invalid(
      `const search = useCallback(async (q) => {
      try {
        const { data } = await axios.get('/api/find', { params: { q } });
        setFound(data);
      } catch (error) {
        setFound([]);
      }
    }, []);`,
      undefined,
      { reader: 'get' },
    ),
    invalid(
      `const typed = async (e) => {
        const value = e.target.value.trim();
        setText(value);
        const res = await fetch(\`/api/find?q=\${value}\`);
        const rows = await res.json();
        setFound(rows);
      };`,
      'onChange={typed}',
    ),
    invalid(
      `const findWords = async (q) => (await fetch('/api/find?q=' + q)).json();
      const search = async (q) => { setFound(await findWords(q)); };`,
      undefined,
      { reader: 'findWords' },
    ),
    invalid(`const search = async (q) => {
      const res = await fetch('/api/find', { method: 'POST', body: JSON.stringify({ q }) });
      setFound(await res.json());
    };`),
    invalid(`const search = async (q) => {
      if (kind === 'word') {
        setFound(await (await fetch('/api/words?q=' + q)).json());
      } else if (kind === 'name') {
        setFound(await (await fetch('/api/names?q=' + q)).json());
      }
    };`),
  ],
});

const HANDLER =
  'onChange={async (e) => { const q = e.target.value; const res = await fetch(`/api/find?q=${q}`); setFound(await res.json()); }}';
const NAMED = `async function search(q) {
  const res = await fetch('/api/find?q=' + q);
  setFound(await res.json());
}`;

function got(call: string) {
  return `const search = async (q) => { setFound(await ${call}); };`;
}

tester.run('react-no-out-of-order-response: requests and handlers', rule, {
  valid: [
    valid(searching('lastQuery = q;', 'setFound(rows);')),
    valid(got('kind.api.get("/api/find", { params: { q } })')),
    valid(got('api.get(pathOf(q))')),
    valid(SEARCH.replaceAll('search', 'store'), 'xml:onChange={(e) => store(e.target.value)}'),
    valid(
      `const send = async (q) => (await fetch('/api/x', { method: 'POST', body: q })).json();
      const change = async (q) => { setFound(await send(q)); };`,
      'onChange={(e) => change(e.target.value)}',
    ),
  ],
  invalid: [
    invalid('', HANDLER),
    invalid(NAMED),
    invalid(SEARCH, '{...rest} xml:lang="en" onChange={(e) => search(e.target.value)}'),
    invalid(got("api.get('/api/find', { params: { q } })"), undefined, { reader: 'get' }),
    invalid(got('api.get(`/api/find/${q}`)'), undefined, { reader: 'get' }),
    invalid(
      `const load = async (q) => (await fetch('/api/find?q=' + q)).json();
      const search = async (q) => { setFound(await load(q)); };`,
      undefined,
      { reader: 'load' },
    ),
    invalid(searching('', 'const box = {}; box.rows = rows; setFound(rows);')),
    {
      filename,
      code: field(SEARCH).replace('<Input ', '<Form.Input '),
      errors: [{ messageId: 'outOfOrder' }],
    },
    {
      filename,
      code: field(SEARCH).replace('[found, setFound]', '[, setFound]'),
      errors: [{ messageId: 'outOfOrder' }],
    },
  ],
});

tester.run('react-no-out-of-order-response: checks around the answer', rule, {
  valid: [
    valid(searching('', 'isLatest(q) && setFound(rows);')),
    valid(searching('', 'switch (kind.open) { case q: setFound(rows); }')),
    valid(searching('', 'if (kind?.isOpen) setFound(rows);')),
    valid(searching('', 'if (kind!.isOpen) setFound(rows);')),
    valid(searching('', 'if (this.open) setFound(rows);')),
    valid(searching('', 'setFound(() => rows);')),
    valid(searching('', 'setFound();')),
    valid(searching('if (kind) return;', 'setFound(rows);')),
  ],
  invalid: [
    invalid(searching('', 'rows.length > 0 && setFound(rows);')),
    invalid(searching('', "if (['word'].length > 0) setFound(rows);")),
    invalid(searching('if (MOST) return;', 'setFound(rows);')),
  ],
});
