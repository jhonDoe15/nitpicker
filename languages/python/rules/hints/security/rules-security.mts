import {
  SQL_STRING_FORMATTING,
  TLS_VERIFICATION_OFF,
  WEAK_HMAC,
  HTTP_WITHOUT_TIMEOUT,
  CLIENT_WITHOUT_TIMEOUT,
  UNSAFE_DESERIALIZATION,
  PERMISSION_NAME_WITHOUT_APP_LABEL,
} from '../../../catalog/rules/ids/runtime-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import { parseEffect } from '../subject/subject.mts';
import type { RuleHint } from '../hint-types.mts';
import type { Libraries } from '../../libraries/typed/library-types.mts';

const DOLLAR = '$';

type Placeholder = { call: string; list: string; condition: string };

const FORMAT_STYLE: Placeholder = {
  call: '`cursor.execute("SELECT * FROM users WHERE id = %s", (user_id,))`',
  list: '`", ".join(["%s"] * len(ids))`',
  condition: '`conditions.append("name = %s")`',
};

const PLACEHOLDERS: Readonly<Record<string, Placeholder>> = {
  asyncpg: {
    call: '`await conn.fetch("SELECT * FROM users WHERE id = $1", user_id)` in asyncpg',
    list: `\`", ".join(f"${DOLLAR}{n}" for n in range(1, len(ids) + 1))\``,
    condition: `\`conditions.append(f"name = ${DOLLAR}{len(values)}")\``,
  },
  sqlite: {
    call: '`cursor.execute("SELECT * FROM users WHERE id = ?", (user_id,))` in sqlite3',
    list: '`", ".join(["?"] * len(ids))`',
    condition: '`conditions.append("name = ?")`',
  },
  named: {
    call: '`await database.fetch_all("SELECT * FROM users WHERE id = :id", {"id": user_id})`',
    list: '`", ".join(f":id_{n}" for n in range(len(ids)))`',
    condition: '`conditions.append("name = :name")`',
  },
  format: FORMAT_STYLE,
};
const ASYNCPG_CALLS = /\.(?:fetchrow|fetchval)$/u;
const NAMED_CALLS = /\.(?:fetch_all|fetch_one|fetch_val)$/u;

function placeholderStyle(subject: string, database: string | undefined) {
  if (ASYNCPG_CALLS.test(subject)) {
    return 'asyncpg';
  }
  if (NAMED_CALLS.test(subject)) {
    return 'named';
  }
  return database === undefined || PLACEHOLDERS[database] === undefined ? 'format' : database;
}

function sqlAllowed(subject = '', libraries: Libraries = {}): string {
  const style = PLACEHOLDERS[placeholderStyle(subject, libraries.database)] ?? FORMAT_STYLE;
  return `Pass the values as query parameters: ${style.call}, \`session.execute(text("SELECT * FROM users WHERE id = :id"), {"id": user_id})\` in SQLAlchemy, \`Model.objects.raw("... WHERE id = %s", [user_id])\` in Django. Build placeholder lists from placeholders alone (${style.list}) and optional filters as ${style.condition} joined with \`" AND "\`. A table or column name comes from a fixed lookup (\`COLUMNS[key]\` over a dict of constant names), a check against a constant set that stops otherwise (\`if column not in ALLOWED: raise ValueError(column)\`), a \`Literal[...]\` or \`Enum\` value, the schema (\`table.name\`, \`model._meta.db_table\`), or a quoting call (\`psycopg.sql.Identifier(name)\`, \`dialect.identifier_preparer.quote(name)\`).`;
}

const TLS_ALLOWED =
  'Keep verification on in every environment and trust the certificate authority instead: `requests.get(url, verify="/etc/ssl/private-ca.pem", timeout=10)`, `ssl.create_default_context(cafile=ca_path)`, `tlsCAFile=ca_path` for MongoDB, or `REQUESTS_CA_BUNDLE` and `SSL_CERT_FILE` pointing at the bundle. A server that asks for optional client certificates uses `ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)` with `verify_mode = ssl.CERT_OPTIONAL`; a server context that loads its own certificate needs no `verify_mode = ssl.CERT_NONE` line: delete it.';

const TIMEOUT_ALLOWED =
  'Pass a timeout in seconds: `urllib.request.urlopen(url, timeout=10)`, `session.get(url, timeout=10)`, or set `socket.setdefaulttimeout(10)` once at startup for `urllib`; an `httpx` client keeps its 5 second default unless you pass another number (`httpx.Client(timeout=10)`), never `timeout=None`.';

const CLIENT_TIMEOUT_ALLOWED =
  'Set a statement timeout where the connection is made: `options="-c statement_timeout=30000"` for psycopg (in `connect_args` for a SQLAlchemy engine, in `OPTIONS` for Django), `command_timeout=30` for asyncpg. An exception fits only for a connection meant to wait without a limit, such as a migration runner, or when the database role sets the timeout.';

type Loading = readonly [string, string, string];

const YAML_LOADING: Loading = [
  '',
  'can build arbitrary Python objects from the document',
  'Load YAML with `yaml.safe_load(text)`, `yaml.safe_load_all(text)` for several documents, or `Loader=yaml.SafeLoader` (or a subclass of it).',
];

const LOADING: readonly Loading[] = [
  [
    'torch.',
    'unpickles arbitrary objects from the file with `weights_only=False` or a `pickle_module`, and by default on torch below 2.6',
    'Load tensors with `torch.load(path, weights_only=True)`, which holds on every torch version, or store them with `safetensors` (`safetensors.torch.load_file(path)`).',
  ],
  [
    'joblib.',
    'unpickles arbitrary objects from the file',
    'Store models with `skops.io.dump` and load them with `skops.io.load(path, trusted=[...])`, store arrays with `safetensors`, and plain data as JSON.',
  ],
  [
    'cloudpickle.',
    'unpickles arbitrary objects from the data',
    'Exchange plain data as JSON (`json.loads(text)`), or validate it into a model (`Model.model_validate_json(text)`).',
  ],
  [
    'keras.',
    'with `safe_mode=False` runs arbitrary code stored in the model file',
    'Load models with the default `keras.models.load_model(path)` (`safe_mode=True`).',
  ],
  [
    'tensorflow.',
    'with `safe_mode=False` runs arbitrary code stored in the model file',
    'Load models with the default `tf.keras.models.load_model(path)` (`safe_mode=True`).',
  ],
  [
    'lxml.',
    'expands external entities or fetches them from the network',
    'Parse with `defusedxml.lxml`, or `etree.XMLParser(resolve_entities=False, no_network=True)` (the defaults keep the network off).',
  ],
  [
    'numpy.',
    'unpickles object arrays with `allow_pickle=True`',
    'Load plain arrays with `numpy.load(path)` (the default `allow_pickle=False`), and store objects as JSON.',
  ],
  [
    'ruamel.yaml.YAML',
    'builds arbitrary Python objects from the document',
    'Load YAML with `YAML(typ="safe")`, or the default round-trip `YAML()`.',
  ],
  YAML_LOADING,
];

function loadingAdvice(subject = ''): Loading {
  return LOADING.find(([prefix]) => subject.startsWith(prefix)) ?? YAML_LOADING;
}

export const RULES_SECURITY_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [SQL_STRING_FORMATTING],
    describe: (subject) => `\`${subject}\` runs a query built by formatting a string`,
    allowed: sqlAllowed,
  },
  {
    tool: RULES_TOOL,
    rules: [TLS_VERIFICATION_OFF],
    describe: (subject) =>
      `\`${subject}\` turns off TLS certificate verification, or lets the environment turn it off`,
    allowed: TLS_ALLOWED,
  },
  {
    tool: RULES_TOOL,
    rules: [WEAK_HMAC],
    describe: (subject) =>
      `\`${subject}\` signs with HMAC-MD5, which is no longer approved for message authentication`,
    allowed:
      'Sign with `hmac.new(key, message, hashlib.sha256)` and compare with `hmac.compare_digest`; HMAC-SHA1 is accepted where a protocol fixes it (TOTP, OAuth 1.0a).',
  },
  {
    tool: RULES_TOOL,
    rules: [HTTP_WITHOUT_TIMEOUT],
    describe: (subject) => `\`${subject}\` can wait forever: it has no timeout`,
    allowed: TIMEOUT_ALLOWED,
  },
  {
    tool: RULES_TOOL,
    rules: [CLIENT_WITHOUT_TIMEOUT],
    describe: (subject) =>
      `\`${subject}\` has no statement timeout, so a stuck query holds the request and its database connection for good`,
    allowed: CLIENT_TIMEOUT_ALLOWED,
  },
  {
    tool: RULES_TOOL,
    rules: [UNSAFE_DESERIALIZATION],
    describe: (subject) => `\`${subject}\` ${loadingAdvice(subject)[1]}`,
    allowed: (subject) => loadingAdvice(subject)[2],
  },
  {
    tool: RULES_TOOL,
    rules: [PERMISSION_NAME_WITHOUT_APP_LABEL],
    describe: (subject) => {
      const { path, fields } = parseEffect(subject);
      const [owner = 'has_perm()'] = path;
      const [name = '<codename>'] = fields;
      return `\`${owner}\` checks the permission \`${name}\` without an app label: Django compares the full \`app_label.codename\` string, so a bare name never matches a global permission and the check is false for every user`;
    },
    allowed: (subject) => {
      const [name = '<codename>'] = parseEffect(subject).fields;
      return `Write the permission as \`app_label.${name}\` (the app label of the model that owns it). A check of an object permission through django-guardian takes the bare codename together with the object.`;
    },
  },
];
