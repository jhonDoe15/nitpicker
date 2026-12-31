# Engine, TypeScript

## Runners in the engine (`engine/src/typescript/runner/`, `engine/src/project/`)

A TypeScript runner that has moved to the engine is one call: `typescript-runner --request <file> --out <file>`. The
adapter (`adapters/typed/engine-report/`) writes the request, copies the report to its stdout as it is and words a
failure. The request holds the paths of the resolved policy and of the file listing, and `facts`: values that only Node
can work out, by name. A missing fact is a tool error. Nothing falls back to TypeScript.

- `Project` holds what every runner asks for: policy, layout, code files, texts and manifests. It can be shared by
  threads. A step takes its threads from rayon's pool (`join`, `par_iter`), and `Known` works each value out once: a
  second thread that asks for it waits, so working a value out must not start parallel work itself.
- The listing holds all files of the project and, apart, those under each source and test root, because a root can be a
  repository of its own. A root that does not exist is `null`, and a root that is not listed is a tool error.
- `Report` ends every runner the same way: it offers an exception in the message, leaves out what the policy accepts,
  puts the metrics of one function together and writes the rows.
- Globs, exceptions, identities and rows exist in TypeScript too, because core and the other languages use them. Both
  sides are tested against the same files: `shared/paths/glob-cases.json`, `shared/exceptions/engine/`,
  `shared/report-output/engine/` and, for the layout, `preset/layout/test-support/layout-cases.json`. A change on one
  side fails its test until the case file has the new answer, and then the other side's until it has the change too.
- `glob-cases.json` holds a digest per first character over every glob of up to three characters, so new syntax cannot
  go unnoticed. `rule-tools.json` lists the tools of every rule and whether
  its findings offer an exception, and the engine reads that file.
- `?` in a glob takes one UTF-16 code unit, as in JavaScript. The matcher replaces a character outside the Basic
  Multilingual Plane with two stand-ins, in the glob and in the path.

## The import graph and its checks (`engine/src/typescript/import_graph/`)

`typescript-import-graph` makes the graph dependency-cruiser 18.2.0 makes, and in the same call the reports of the
checks that read it: `dependency-architecture`, `coupling`, `entry-points` and `test-runtime`. It reads one request line
from stdin and answers with one line. `engine-graph/engine-cruise.mts` writes the request and `graph-checks.mts` names
the report files.

- **What Node does before the call.** The config is code: it is loaded, merged with the project's own config and
  normalized by the modules of dependency-cruiser, and the tsconfig is read by `typescript`. The engine gets the result.
- **Questions.** Some files only dependency-cruiser can read (`.vue`, `.svelte`, CoffeeScript, a file the engine's
  parser and TypeScript read differently), and some names only it can look up (`imports` and `exports` of a package,
  a mapping of tsconfig paths the engine does not follow). The engine writes a line `{"questions": [...]}` with those of
  a whole step of the walk and reads a line with as many answers. dependency-cruiser is loaded at the first question.
  It keeps its resolver between calls, and only its own cruise clears it. `freshResolving` clears it for each graph,
  because one host makes the graphs of several packages.
  A file it fails on is left out of the graph with a notice, as before.
  Under `experimentalDecorators` the engine reads decorated files too, and under `emitDecoratorMetadata` it keeps
  the imports that the metadata of decorated declarations names. It leaves a file to the compiler when a decorator
  loads a module, when the metadata depends on a `strictNullChecks` the config does not set, and when metadata is
  emitted without `experimentalDecorators`. With `importHelpers` the compiler makes the whole graph.
- **When dependency-cruiser makes the graph.** The engine answers `{"uncovered": "<reason>"}`, the reason goes to
  stderr, and the real tool runs in the same process:
  - an option of the project's own config that `config/options.rs` does not list as followed or without effect:
    `webpackConfig`, `babelConfig`, another `parser` or `externalModuleResolutionStrategy`, `detectJSDocImports`,
    `detectProcessBuiltinModuleCalls`, `exoticRequireStrings`, or a key of `enhancedResolveOptions` besides
    `extensions`. Options nitpicker owns, such as `focus` or `cache`, never get that far;
  - a rule about folders (`scope`), licenses, instability or the dependency type `deprecated`;
  - a pattern that dependency-cruiser refuses as unsafe, so that its own message is reported;
  - a list under `via.pathNot` or `viaOnly.pathNot`. dependency-cruiser joins that list with commas, or fails with
    `pAll.replaceAll is not a function` when the pattern refers to a group: a known upstream bug;
  - a source given as a glob or an absolute path, or one outside the project with `combinedDependencies`;
  - a project on Plug'n'Play.

  The engine then checks that graph (`--report <file> --checks <file>`), so each check has one implementation.

- **One graph per side.** The four checks are written by the call that makes the graph. The first analyzer that asks
  makes it (`buildOnceAsync`), the others read their file. A check that cannot be made fails alone: its reason is in
  `failed`, under the name of its analyzer.
- **Order.** Violations keep dependency-cruiser's order. Findings are sorted by the project's fixed collation
  (`engine/src/engine/collation.rs`), which does not change with the language of the machine. That is a known
  difference: the TypeScript these checks replaced sorted by the machine's own language.
- **Module names of tests.** The test runtime check reads them itself, from the tree of the file. A script with a syntax
  error is read by the tokens of `import_scan/scanner.rs`, because TypeScript's parser goes on after an error and
  oxc's keeps nothing. A component (`.vue`, `.svelte`) is read by its `<script>` parts. Known difference: after a
  half-written `import {` or `function (`, TypeScript loses the next import, and the check still counts it.
- **Which extensions are followed.** Known upstream bug: dependency-cruiser decides it once per process, at the first
  import it resolves. When that import is `./a.js` for a file `a.ts`, only `.ts`, `.tsx` and `.d.ts` files count as
  followable for the whole run. The engine always uses the whole list, and `freshResolving` gives dependency-cruiser the
  whole list for each graph it makes.
- **Inherited `paths`.** Known upstream bug: without a `baseUrl`, dependency-cruiser resolves the `paths` of a tsconfig
  from the folder it runs in. A package that inherits them from the root of a monorepo then loses each import that uses
  them. The tsconfig written for the graph states inherited `paths` with absolute targets (`withInheritedPaths`), so
  the engine and dependency-cruiser both resolve them as TypeScript does.

## One pass over the files (`engine/src/pass/`)

`nitpicker-engine project-checks --steps <file> --out <file>` answers several commands in one run. Each line of the
steps is one command, a JSON array of its name and arguments, and each command writes its own `--out` file. The run's own
`--out` has a line for each command: `null` when it answered, else its exit status and what it said.

- A command that starts by reading its files one at a time is a `Step`: `typescript-runner`, `typescript-functions`,
  `stated-values`, `helpers` and the checks that judge one script at a time (`typescript/support/each_file.rs`). The steps share one pass,
  in which a file is read and parsed once and its scopes are built once, whichever of them ask (`Opened`,
  `ParsedFile::nodes`, `ParsedFile::tree`, `ParsedFile::units`). A step keeps its facts of each file and answers after the pass.
- Such a command on its own is a pass with one step, so there is one way to read a file.
- The other commands of the list follow one by one after the pass.
- A crash of one step on a file hands the file back for that step only, and a command that stops leaves the others their
  answers (`engine::stop::family`).
- `Opened::script` compares the text a step wants with the shared one. `typescript-runner`, `typescript-functions` and `helpers` read a file
  with its byte order mark or carriage returns otherwise than the others, and parse such a file for themselves.

## The test-only export scan (`engine/src/typescript/module_links/`)

`typescript-module-links` reads what each module imports, re-exports and reads, and walks the re-export graph as
`preset/unused-api/test-only/reexport-graph.mts` does. Node asks it twice per package (`test-only/engine/engine-scan.mts`):
first whether the entry files pass anything on, then, with the support, public and production files, which chains end
in a declaration a support file uses, and which of those declarations each of the three lists reaches. The call is a
one-step `project-checks`, so the run's session answers it where there is one and keeps what it resolved for the next
package. Node walks the graph itself (`node-scan.mts`) when there is no engine, a file does not parse cleanly or the call fails
(with a warning).
Which files are entries or public, and the match with knip's report, stay in Node.

## Rules that are on for a file (`engine/src/typescript/rules/on_here.rs`)

`--rules` of `typescript-lint` holds for the whole call. The setting `rules=<rule,rule>` of a file names those of them
that are on there. `lint_text` then leaves out each function of which no rule is on, gives the others only the names
that are on, and drops what a function that serves several rules still reports for one that is off. Rows that no config
turns on (`typed::PROBES`) and rows that start with `!` or `_` are not touched. A file without the setting gets every
rule of the call. Settings are shared strings (`Setting`), because thousands of files have the same lines.

## What a rule is told about a file (`engine/src/typescript/lint_facts/`)

Some rules need more than the text of a file: its place in the layout, the manifests and libraries around it, or the
names beside it. The settings of the file then hold `project=<file>` and one line `facts:<rule>=<options as JSON>` for
each such rule. The engine replaces each of these lines by its answers, one setting `<rule>.<fact>=<answer>` each, before
the rules run. Files share the lines, so each is read once.

The file of `project=` is JSON that nitpicker writes once in a run (`preset/eslint-plugin/engine/project-description.mts`):

- `root`, and `base` when the reported paths start in another folder
- `policy`: the resolved policy, if there is one
- `listing`: a file with the absolute path of each file of the repository around the project, one on each line. Rules
  that follow calls through the program read from it which files are test sources
- `setupFiles`: the files the test runner loads before the tests
- `timeouts`: the limits for unit and integration tests, and those of each part of the tests with limits of its own
- `libraries`: the tables of validation and logger libraries

A rule the engine knows no facts for, or a project it cannot read, is a tool error. Three answers cost too much for
every file, so Node gives them once a finding asks (`data.conditions`): `not-collected` (whether another runner collects
the test, or a test imports the file), `not-entry-point` (whether the options name the file as an entry point) and
`no-global-trimmer` (whether the project trims all request text in one place). Only `no-ui-framework-in-domain` is still
told its fact by Node, because it follows imports with TypeScript's own resolution.

Two rules used to ask Node about nearly every finding, and nearly every answer was "no finding". They now look for the
common answer themselves, and ask only without it. Neither ever decides that there is a finding:

- `test-must-use-production-runtime` is settled when an import names a file below a source root by its text alone. Node
  still resolves aliases, packages and helpers that import production code in their turn
- `untested-round-trip` is settled when a test named like the file (`store.test.ts` for `store.ts`) has one test call
  that names both functions. Node still reads all tests of the project and follows their helpers

## Lint plan (`engine/src/typescript/lint_config/`)

`nitpicker-engine typescript-lint-plan` reads a request from stdin. Its first line is `{"root", "patterns"}`, which is
answered with the files the globs name, or `{"root", "files"}`, followed by an evaluated ESLint config as data, which is
answered with the files in groups that have the same rules, globals and settings:

- `entries`: the entries of the flat config in order, ESLint's default ones first. `scope` holds `files`, `ignores` and
  whether there is nothing but `ignores` (`onlyIgnores`); a pattern is a glob or, for one that is a function, the
  `{"paths"}` it takes. `refused` is why ESLint takes no file with the entry
- `accepted`: for each rule, the options that run in another form than they are written in (`runs`), or that ESLint
  refuses (`refused`)
- `rules`: message texts of each rule and whether it needs types. A rule of a plugin whose name stands for several
  plugins is listed as `<rule>#<number>`, and `pluginCopies` of an entry says which number it means
- `metadataProjects`: the tsconfig files that emit decorator metadata. In a file with a decorator the rule that wants
  `import type` is off then, because a type that metadata names has to stay an import

Globs are matched as minimatch matches them for ESLint, and listed as `globSync` of Node lists them
(`engine/src/typescript/minimatch/`), except that a link to a missing file is left out, because every listed file is
read. That is another dialect than picomatch, which the project's own globs use.

## Lint policy (`engine/src/typescript/lint_policy/`)

`policy.json` is nitpicker's own lint policy for TypeScript and JavaScript: the entries of an ESLint config in order,
as data. A request with `"shipped": true` gets its plan from it, so a project without lint rules of its own needs no
config from Node. `typescript-lint-policy` answers with the same entries for ESLint itself.

- `name` says which part of the policy an entry belongs to
- `when` is the condition a project has to fulfil for the entry, such as `react & !nativeApp`; `each` repeats the entry
  for every item of a list
- `$name` stands for a value of the project, `...$name` puts a list in place, `$eachSourceRoot` repeats globs below
  every source root, and `$when` picks one of several values
- `typed` entries are parsed with the types of `tsconfig.quality.json`
- `scopes` names the conditions whose rules an exception may name in a project without them, such as a React rule
- `rules.generated.json` holds the message texts of each rule and whether it needs types

`coding-standards.json` holds the entries of the `coding-standards` check in the same form. A request with
`"codingStandards": true` asks about them. They need no value from Node, only the globs of the project's layout.

The values come from the project's policy file, `package.json` and layout (`values/`). `policy-request.mts` adds what only
Node works out so far, such as the installed React version, setup files and HTTP clients with a timeout for the project.

## Functions that may be copies (`engine/src/typescript/functions/`)

`nitpicker-engine typescript-functions --project <folder> --in <file> --out <file>` reads the functions of a project in
one process. Each input line is a file, its path in the project as a JSON string. A name the file imports stands for the
module it leads to (`Links::names`, see below). The output is JSON lines: a `{"unit"}` for each function that Node
judges alone, in input order, then a `{"report"}` line for each near-duplicate finding over all the functions
(`near::report::report_of`), with the fields of a `near-duplicate-report` line. With `--excepted <file>`, a file name per
line as a JSON string, no finding names a function of those files.

- A function is handed back when `near/kept/` says that a rule may find something in it alone: a comparison of a call with
  a number (`result-slip`), which may keep too much, or branches that `duplicate-branch` reports
  (`engine/src/branches/`). No function with a finding is dropped.
- `near/inline.rs` puts the code of a small helper of the same file in place of a call to it, as
  `shared/near-duplicates/proof/inline.mts` does for the rules that still inline in Node; a change to one goes into the other.
- A file whose strings may hold half of a surrogate pair is read through JSON first, so that its texts compare as
  JavaScript compares them.

## Rules over all modules of a project (`engine/src/typescript/structure/project/`)

The `structure` runner of `typescript-runner` reads every production file once and judges what needs all of them: copies,
colliding names, edits of one of two copies, modules that repeat parts, another feature's persistence, and in a project
with React components of a library and icons. The limits of the next section run beside it. The structure check calls it
(`preset/structure/structure-findings.mts`) and adds the rules whose code is still in TypeScript.

- A file without a syntax tree is left out: the limits of the same runner name it as `unparsed-file`, with TypeScript's
  own words for the problem (`structure/limits/refused.rs` has its parser read such a file once more). A file whose tree
  the parser recovered past an error is read.
- `files.rs` says which files count as production code and which package each one belongs to: the nearest folder with a
  `package.json`, else its source root.
- `links.rs` says where a module name leads: a file of the project, a package (with its source when that is in the
  repository) or neither, as `resolveModuleSpecifier` does for Node (`Modules::resolution`). A file is one of the project
  when it is below the project folder, the real folder behind it, or the checkout that `node_modules` is linked from.
- `definition.rs` makes the key of a definition: a digest of its text and of each name it reads, with the hash of what
  declares it for a name of its own file, with the module and the name there for an imported one. Two definitions with
  one key are the same.
- `persistence.rs` lists the database packages and the names that define an entity.
- The request fact `baseline` is `null` without a comparison, else the checkout to compare with (`root`) and the files
  that moved since (`moved`). Only then are the text and the untyped tokens of a definition kept, which only
  `sibling-copy-edit` reads. A baseline file with the same text is not parsed, and one without a function that has a
  copy is not read.

## Limits of a project (`engine/src/typescript/structure/limits/`)

The rules that need no other language stand here: which functions and classes a file has, which class one of another
module extends, how deep a feature's folders are, scripts in a TypeScript project, components without a story and packages
whose tests nothing runs. `engine/src/project/limits/` compares the values with the limits and words the findings, for
every language that moves to the engine.

- The numbers and texts are in `shared/limits/limits.json`, and what tells generated code in
  `shared/limits/generator-texts.json`. The analyzers written in TypeScript read the same files.
- Until those languages move, `shared/rules/` judges the same limits in TypeScript.
  `shared/limits/fixtures/limit-cases.json` holds cases both have to answer alike.
- What a pull request's own files must not decide comes from `Project::live()`, the live project: whether it is a
  TypeScript project, and whether most of its components have a story.

## The project rules for every language (`engine/src/project/facts/`)

`copies.rs` (`duplicate-definition`), `collisions.rs` (`exported-name-collision`) and `siblings.rs`
(`sibling-copy-edit`) know no language. They read modules, imports and definitions as
[the shared facts](../shared/facts.md) describe them, and what differs between languages is an argument.

- `similarity.rs` counts the fewest tokens to remove and add between two lists (Myers). A pair and a run may only do so
  much work, counted in steps and not in time, so a result does not depend on the machine.
- `unique` gives each finding once and in the order of `localeCompare`, which findings are listed in.

## Rules over the definitions of all modules (`engine/src/typescript/structure/families/`)

`parallel-modules` and `repeated-key-table` compare the definitions of every production file.

- A default export and the handler of an HTTP method are entries, under whichever name they are exported.
- `parallel.rs` buckets the definitions by name (`words.rs`, `buckets.rs`), compares the bodies in a bucket
  (`bodies.rs`) and joins what matches (`groups.rs`). The limits are described under Module families in
  [the shared facts](../shared/facts.md).
- `key_tables.rs` reads the tables of a constant from its tokens. A key called `constructor` or `toString` is a key like
  any other. The TypeScript version looked tokens up in an object, found the inherited member and took such a name for
  a bracket.

## Copied code (`engine/src/token_copies/`)

`nitpicker-engine token-copies --in <file> --out <file>` finds the copies of every language with the published crates of
jscpd 5.0.16 (`cpd-finder`, `cpd-tokenizer`, `cpd-core`), unmodified. `core/tooling/jscpd/token-copies/token-copies.mts`
is its only caller.

- Each input line is one scan: the settings of a jscpd config file that nitpicker sets, and `project`, the absolute
  folder that `path` starts from. Each output line is its report: `sources`, the number of files with enough tokens, and
  `duplicates`, with the fields of jscpd's JSON report that nitpicker reads.
- jscpd's crates want oxc 0.144. `engine/stubs/oxc_*` are crates of that version that only pass on the engine's own oxc,
  so there is one parser in the binary. An oxc update has to keep the few parts that `cpd-tokenizer` uses.
- What only jscpd's program does is written again: the size limit of 1 MB with its units, and names relative to the scanned
  folder. The library fills in every other default.
- jscpd's `threshold`, which fails a scan with a larger share of copied lines, is left out on purpose. Overlapping
  copies count their lines more than once and the scan of blanked files reads only those that can hold a copy, so even
  a threshold of 100 % could fail and hide every copy.
- jscpd's program reads the tokens of each file twice, to count them and to compare them. `sources.rs` reads them once.
- `renamed` names TypeScript and JavaScript files to compare once more with their names and values blanked
  (`engine/src/typescript/renamed/`). They stay in memory, and count as files of a folder that is scanned whole.

Files that cannot hold a renamed copy are left out first (`engine/src/typescript/renamed/copies.rs`): only files that may
share a run of `minTokens` tokens with another file, or repeat one themselves, are read by jscpd, which pairs nothing
shorter.

- The tokens counted here are words and single characters, which every token of jscpd consists of. White space between
  tags is a token to jscpd, so `.tsx` files are compared with runs half as long.
- To compare every run would cost more than jscpd saves. Of each run only the smallest hash of its shorter runs counts,
  which equal runs have in common, so some files without a copy stay and no file with one is lost.
- Every file is read when the project sets `ignoreCase` or `ignorePattern`. A file with a byte order mark after its
  start is always read, because jscpd takes the mark for a token when it does not parse the file.

## Formatted scripts (`engine/src/typescript/settled/`)

`nitpicker-engine settled-files --files <list> --options <json> --out <file>` lists the scripts, JSON and YAML
files that Prettier would leave as they are, so that it only has to read the others. A script is settled when oxfmt's formatter
prints it as it stands. `adapters/prettier/prefilter/settled-files.mts` is the only caller.

- JSON is not judged with the formatter, because oxfmt keeps arrays that Prettier joins. `json/` prints it as Prettier's
  `json` printer does, and `package.json`, `package-lock.json` and `composer.json` as `JSON.stringify` does. Anything
  else in the file (a comment, a number written another way, a wide character near the line end, an array index as a key
  of a package file, more than 200 levels) leaves it to Prettier.
- A script is also left to Prettier when a full semantic check reports anything or it holds a legacy octal, a `-->`
  comment or a `<!--` outside literals and comments, since Prettier may refuse to parse it (`parses.rs`), and under
  `objectWrap: collapse`.
- Known upstream bug: Prettier does not print some deeply indented JSX the same way twice (a blank line appears between
  `<br />` and a following `(` at tab width 8). The formatter keeps the text as written, so such a script is settled.
- YAML is judged in `yaml/`, which knows one strict block style: mappings and sequences indented by two, keys and
  scalars of one line in the quotes Prettier gives them, `|` and `>` block scalars and comments on lines of their
  own, and a text that parses. A long line is kept as it is, since Prettier never folds a scalar without
  `proseWrap`, which this check does not take; it does break a long `[]` or `{}`, and moves a block scalar below a
  long key, so such a line has to be ASCII and within the width. Anything else (other flow collections, `|+` and
  `>+`, anchors, tags, `---`, a comment after a value) leaves it to Prettier. Check a change to it against Prettier
  on real YAML files with random edits.

- The formatter is `oxc_formatter` 0.83.0, unmodified. It is not on crates.io, so Cargo takes it from the tag
  `oxfmt_v0.83.0`; `[patch]` in `Cargo.toml` gives it the published crates of its release, oxc 0.163.0. The engine's rules
  stay on their own oxc release, because a newer tree changes what they match, so the engine holds two. Only this module
  uses the formatter's: text goes in, a yes or no comes out. The copy goes once the engine is on the same release.
- Prettier's options come in complete. An option or a value the formatter does not have settles nothing.
- Prettier formats the CSS, GraphQL, HTML and Markdown in a template, the formatter here does not. A script with such a
  template is left to Prettier (`embedded.rs`). Templates without a tag are found by their marks (`/* HTML */`, `css={`,
  `@Component`, ...) in the spelling of Prettier's own print, since a script that spells them otherwise is not formatted.
- Some forms are kept by the formatter and printed in another way by Prettier (`apart.rs`): a broken union that fits on
  one line, JSX as the value of a class field, a cast comment before a bracket, `(infer X)`, a dotted base after type
  parameters on lines of their own, a comment after `&`, a comment between `=` and a parenthesis, and a split union followed by `= value`. A script with one of them is left to Prettier. The last
  lines of a union whose earlier member spans several lines are not such a form: that union can never fit on one line.
- A union that is too long for the line it starts on and fits on the next one stays on that line in Prettier and gets a
  line per member in the formatter. A script whose only differences are such unions (`unions.rs`: the joined members are
  the line, which fits, would not fit behind the line before it, and holds no comment and no wide character) is settled.
- Look for more such forms after an update by fuzzing: print scripts of real projects with one of the two at widths of
  40 to 100, and compare what the other makes of them.

## List rows that fetch (`engine/src/typescript/row_fetches/`)

`nitpicker-engine list-item-fetch --out <file> --project <folder> --files <list>` reads the listed `.tsx` and
`.jsx` files and reports, at the element inside the list's `.map`, a row that asks for its own data. It starts at a
list over runtime data, follows the elements the row renders and the hooks they call into other project files, and
tracks which values hold data of the list entry.

A finding needs all of this:

- A `useQuery`, `useSuspenseQuery`, `useInfiniteQuery`, `useSuspenseInfiniteQuery` of TanStack Query, or `useSWR`,
  whose key holds a field of the entry that tells rows apart (the entry itself, or a field named like `id`, `ids`,
  `slug`, `key`, `name`, `sha`, `email`, `url` or `handle`).
- A request the project could answer in bulk: a path of its own server (`'/...'`) or `fetch`/`axios` reached from
  the query's arguments, and no `http://` or `https://` URL.

It stays silent for literal and constant lists and `slice(0, n)` with `n` up to 5; for elements behind a condition
on anything but the entry and query answers, passed as a prop, or wrapped in a component whose name says it may not
render yet (dialog, tooltip, menu, tabs, details and similar); for `enabled` that reads more than the requested
value; for `initialData`, `placeholderData` or `fallbackData`; and in files that fill the query cache or batch
lookups. It does not see requests made in effects, render props, class components or other query libraries.

## Environment variables in browser code (`engine/src/typescript/client_env/`)

`nitpicker-engine undefined-client-env --out <file> --project <folder> --files <list>` reads the listed files of each
app and reports, at the read, an environment variable that browser code reaches and the bundler leaves undefined, when
nothing gives the browser a value of its own. The app of a file is the nearest folder above it with a `next.config.*`,
a `vite.config.*` or a `package.json`. Without a bundler config it is a Next.js app when `dependencies` lists `next`,
and a Create React App when the `package.json` uses `react-scripts`; otherwise nothing is read. Each finding carries
the variable in `data.subject`, which is what identifies it.

Where the browser code starts:

- Next.js: modules with the `'use client'` directive (a text that only mentions it does not count),
  `instrumentation-client.*`, and the default export and `getInitialProps` of pages.
- Vite: `import.meta.env` in every module, except in files that a server run by Bun is made of. `process.env` counts
  only in what the script of `index.html` reaches.
- Create React App: `src/`, without `setupProxy`, `setupTests` and tests.

From there it follows, through up to 7 imports, only what is used: named exports, members of objects and of what
functions return, called methods with what their class sets up, and `import()`. Loading a module also runs its top
level, so a variable without which that certainly throws is reported there: an explicit throw, a required schema key,
a lookup helper that throws, also over a list of names, or a use such as `.split()` or `new URL()`. One statement that
throws is one finding: it is for the variable whose test settles the throw, and names the others that the same check
wants. A module imported only for its side effects (`import './monitor'`) also runs what its statements use, unless
they do without the value. Modules that never load in the browser are not read: type-only imports, imports that
nothing uses in a TypeScript file (unless `verbatimModuleSyntax` keeps them), imports that only `getServerSideProps`
and `getStaticProps` use, unused modules of a package with `"sideEffects": false`, and modules that import
`server-only`, `next/headers` or a Node built-in. What a name of another module gives is remembered for the run.

A variable is left out when it lacks the public prefix (`NEXT_PUBLIC_`, Vite's `envPrefix` or `VITE_`, `REACT_APP_`),
and in Next.js also when a public name is not spelled out as `process.env.NEXT_PUBLIC_NAME`: copied, exported, handed
on, a default parameter or looked up by name. Names that `env`, `define`, `DefinePlugin` or `EnvironmentPlugin` spell
out are there, and so are names that a replace plugin lists and names that the app's own code assigns. An app whose
configuration takes names from somewhere it does not show is not judged: that includes a Babel plugin that puts
variables in, and a Vite plugin of the project that sets `envPrefix` or `define`. A package whose `vite.config.*` is
for its tests or a library build, with no page and no script that runs Vite, is judged as part of the app that
imports it.

It stays silent for:

- modules with `'use server'`, and code behind a test that only the server passes, such as
  `typeof window === 'undefined'`, `NEXT_RUNTIME`, or a name like `isServer` or `req`;
- a read next to a public variable or a browser value, a path of the same site (`?? '/api'`), and in a shared module
  any other real default; `''` and a `localhost` address are not real defaults;
- an entry of a settings object, unless browser code takes it out or the object is handed to a request client from a
  package as its address;
- `process?.env`, `import process from 'process'` and `const { env } = process` with a public name, which differ
  between bundlers;
- `process.env` in a Vite app whose code sets `window.process`, or that lists `electron` or `nw`, and the whole of
  other apps that list one of these;
- a value that a check on load cannot settle, such as a parameter that is set again, or an object or list that any code
  of the module may change. A list that code only adds to counts once an entry surely went in
  (`missing.push(name)`, then `if (missing.length) throw`);
- tools' own names (`NODE_ENV`, `CI`, `LOG_LEVEL`, test runners' names).

It does not see `globalThis.process.env`, and `.vue` or `.svelte` files. Other frameworks on Vite (Astro, SvelteKit,
Nuxt, Wasp and similar) have their own rules for names and are not read.

## Requests without a route (`engine/src/typescript/missing_routes/`)

`nitpicker-engine request-without-route --out <file> --project <folder> --files <list>` reads the requests of the
listed files and the routes of the repository's Next.js apps. It reads the folders from the disk, from the nearest
folder above `--project` that holds `.git`, because the list leaves out folders such as `build`, in which routes can
live. It reads them only when a `package.json` at or above a listed file, inside that folder, lists `next`: without
one, no listed file belongs to an app, so it reports nothing and reads no listed file either.

An app is a package that depends on `next` and has a `next.config.*`, a script that runs Next.js, or an `app` or
`pages` folder. Only requests in the files of an app are judged, and calls there to a function that hands its argument
to `fetch`, axios, `sendBeacon` or `EventSource` in one step, also from another package.

A finding is one of two kinds. Every route that Next.js may pick for the address refuses the method: an `app` route
file accepts what it exports, and a `pages/api` handler takes every method unless a check of the method, alone and at
its start, ends in an error, or its last branch does. Or nothing serves the address although the app has another route
under its first segment. `data.subject` is `PATCH /api/templates/*` or `/api/teams`.

A value in an address that is named like a record id stands for the dynamic segment beside it. Any other value may
also name a fixed route or hold several segments. A method and an address that depend on the same condition are paired.

It stays silent when something else may answer: a rewrite or redirect of the Next.js, Vercel or Netlify settings
that covers the address or cannot be read, a page, public file or static file name, a static export, a mock server,
a Vercel function in `api/` or a Netlify function, a middleware that rewrites, names the address or imports a package other than a few
that only let through or refuse, and another JavaScript server or Next.js app with the route. A server or app in
another package silences only a missing route. It is silent too for an address, method or `fetch` it cannot read for
certain.

It does not follow objects of helper methods, forms, chat hooks or `Request` objects, other frameworks with file
routes, or addresses that lack the `basePath`.

A middleware also silences the addresses its matcher covers when it calls `fetch`, answers with `NextResponse.json`
and no status, or reaches more than 8 files, and an Auth0 middleware silences `/auth/`. A `pages/api` handler behind
wrappers is judged only when every wrapper is a function of the repository whose file and local imports never say
`method`.

## Server actions without a sign-in check (`engine/src/typescript/server_actions/`)

`nitpicker-engine server-action-without-auth --out <file> --project <folder> --files <list>` reads the listed files
that start with `'use server'`, by the package they belong to, and follows each exported function through the
project's own modules: everything it mentions, and what that mentions in turn. An action of an app falls into one of
these groups:

- it asks who is signed in: something it reaches calls a function named like `auth`, `requireUser`, `withAuth` or
  `getSession`, or `getUser()` without arguments;
- nobody can tell: it reaches a name or package that may have to do with the caller (`cookies`, `permission`, `owner`,
  `token`), or calls an import that cannot be resolved;
- it asks nothing, and it changes stored records.

The actions of the last group are reported when three or more writing actions of the app ask, and they are more than
half of all that write. Such an action must also itself update or delete a record by an id (`id`, `userId`, `slug`)
that comes from its parameters. The rule knows Prisma, Drizzle, Kysely, Mongoose, Supabase, Firestore's
`collection().doc()` and SQL text. Each finding has the name of the action in `data.subject`, or the name of its file
for a default export without one.

It stays silent for:

- an action that no component or hook imports, also through a barrel, because Next.js gives it no address;
- an action that only creates, or only moves a counter (`views: { increment: 1 }`, `lastSeenAt: new Date()`);
- a filter on a secret (`token`, `code`, `password`), and an action that reads one or runs in development only;
- names that start like part of signing in or like something visitors do (`signUp`, `verify`, `subscribe`, `accept`,
  `track`, `vote`), and names with `guest`, `anonymous`, `newsletter`, `waitlist`, `cart`, `cron` or `demo`;
- a Supabase client that acts as the signed-in user, because the database checks. A client made with the service role
  key, or named after one, counts as a write.

It does not see actions declared inside a component, a change by id that the action leaves to a helper, checks in
`proxy.ts` or `middleware.ts` (a check there covers pages, and an action can be called from any page that is open), or
an action that checks who is signed in but not whether the record is theirs. Like the other `structure` rules it reads
the configured source roots only.

## Props kept in state (`engine/src/typescript/stale_copy/`)

`nitpicker-engine stale-prop-copy --out <file> --project <folder> --files <list>` reads the `.tsx` and `.jsx` files and
reports, at the element, a child component that keeps the first value of a prop. Both sides must hold:

- The child copies the prop, a member of it, or an object or choice built from it into `useState`, reads that state, and
  never sets it from the prop again: not in an effect, while rendering, in a handler, or through a hook that gets the
  setter.
- The parent passes a value from its own state (also through a plain variable or an entry looked up by it), without a
  `key` on the child or on an element around it or a `ref` on the child, and picks another entry for that state from an
  event or an effect while the child stays where it is. Another entry is one that comes from a list (`users.map((user) =>
... setPicked(user))`, `users[1]`, `users.find(...)`), a new key of a looked-up entry, or what a component hands to
  `onSelect={setPicked}`. The setter of a state that starts empty also counts when it is handed on as a setter
  (`setEditing={setEditing}`) and the child is always on screen.
- When the child is shown only for some values, the control that picks must be on screen beside it: conditions that read
  different things count as independent, unless what they read was taken from one value.

It stays silent for:

- props named as a starting value (`initialName`, `defaultTab`), state about how the component looks (`isOpen`, `tab`,
  `step`), and inputs that take both a value and a starting value;
- a dialog, drawer or other cover that is shown only while the value is there, because nothing beside it can be
  clicked. Covers are known by the names of components, classes, styles and roles, and a component of a package counts
  as one when it is the root of the child;
- children inside tabs, menus, routes and other wrappers that may unmount them, children in a list, and JSX that is kept
  in a variable, a table or a property;
- controls that are disabled or hidden by the state, and handlers that return while it is set;
- a state that is only emptied, or replaced by a new version of the same entry.

It does not see a prop that is handed on through a component in between, state held in a store, a context or the URL,
an entry that arrives from a request with no list in sight, a copy through a template text or a method such as
`user.name.trim()`, and class components.

## Spreads that replace each other (`engine/src/typescript/overwritten/halves/`)

`nitpicker-engine overwritten-optional-spread --out <file> --project <folder> --files <list>` reads the TypeScript and
JavaScript files and reports, at the key that is lost, two optional spreads of one object literal that set the same key.
An optional spread is `...(c && {..})`, `...(c ? {..} : {})` and its mirror, or a constant with such a value. All of
these hold:

- The two values are halves of one condition: objects with one operator each, on different sides (lower `gt gte min`,
  `from after start since`, upper `lt lte max to before end until`, `in`, and `not notIn ne nin`, also with `$` or as
  `[Op.gte]`), or two lists under `AND`, `OR`, `$and`, `$or` or `$nor`.
- Each condition asks for an input of its own, such as `from`, `from != null`, `typeof from === 'number'` or
  `ids?.length`, and its value reads that input. A term that both conditions share is ignored.
- Nothing shows that both cannot be given or that the case is handled.

It stays silent when:

- one condition asks for what the other rules out, or the two compare one input with values or ranges;
- one input is computed from the other, or a condition of one reads the other;
- an `if` that asks for both and nothing else, or that compares whether each is given, returns, throws, breaks or continues before;
  `invariant` or `assert` demands the same; or a branch around the object rules one out;
- a union type written in the file types one of the two inputs `never` in each of its members;
- a later spread asks for both, the key is set again after the two, or it is assigned later on the variable that holds
  the object;
- the file is a test.

For `orderBy`, `sort` and `order` the message advises one list and shows no code.

It does not see function values such as `MoreThan(from)`, spreads on a JSX element or assignments in two `if`
statements.

## Merged values that a spread replaces (`engine/src/typescript/overwritten/merges/`)

`nitpicker-engine overwritten-merge --out <file> --project <folder> --files <list>` reads the TypeScript and JavaScript
files and reports, at the key, a property or JSX attribute `k` that a later spread of `x` sets again. `x` is a variable
or a path such as `this.options`, also as `x ?? {}` or `x || {}`, and all of these hold:

- The value of `k` is made from `x.k`, directly, through a variable or through `const { k } = x`: spread into an object
  or list with something else, joined by `+`, a template or a function named for merging (`merge..`, `compose..`,
  `combine..`, `chain..`, `deepMerge..`, `deepmerge..`, `concat`, `join`, `extend`, `assign`, `cn`, `cx`, `clsx`, `classnames`, `twMerge`, `twJoin`);
  changed by a method of it, `new Date`, `String`, `Number`, `BigInt`, `parseInt` or `parseFloat`; meant to win, as in `denied || x.disabled`; or a function
  that calls `x.k` and does something else too, also one that is declared by name or kept by `useCallback`. What
  `useMemo` gives back is read the same way.
- Neither `x` nor `x.k` is written or deleted between reading the value and the spread, also by `Object.assign`,
  `Reflect.set` or `Reflect.deleteProperty`.
- `k` is not set again after the spread.
- No still later spread is of something the value falls back from, which would set `k` as it was meant to be.

A fallback such as `x.k ?? d` (also inside `String` or `Number`), a copy with nothing added (also `slice()` and
`concat()`), `Boolean`, a function that only passes the call on and any other
function that gets `x.k` are left alone, as are test files. A value that takes more than 10,000 expressions or 64
variables in a row to follow is left alone too. It does not see `Object.assign({ headers: .. }, options)`.

## Types that JSON cannot hold (`engine/src/typescript/lossy_json/`)

`nitpicker-engine lossy-json-type --out <file> --project <folder> --files <list>` reads the TypeScript files and reports a
value from `<response>.json()` or `JSON.parse(text)` that is given a type with a `Date`, `Map`, `Set`, `ReadonlyMap` or
`ReadonlySet` in it. The type is given by `as` or `<T>value`, by the declared type of the variable, or by the return type
of the function (`Promise<T>` too), also when the value sits in a variable first or comes from
`.then((response) => response.json())`. The type is followed through aliases, interfaces and what they extend, unions,
intersections, arrays, the values of a `Record`, `Partial` and similar, and into the project's other modules.

It stays silent for:

- a member whose type also allows something JSON holds, such as `string | Date`, and a cast of which only other members
  are read;
- a member that the code around it writes again, or hands to `new Date`, `new Map`, `new Set` or a function named after
  dates;
- a value handed to a reviver, to a function or class of the project that makes dates, maps or sets, or to a function
  named after reviving, converting or parsing;
- `.json()` of an own client: a receiver whose declared type is no response or request, or that was made with `new`;
- files that use `superjson`, `devalue`, `class-transformer` or `serialize-javascript`.

It does not read generic types, classes, mapped types, namespaces and the types of installed packages, types declared
inside a function, nor values that reach their type through a library's type argument, such as `useSWR<Event>`. A
function that converts what another one returns does not silence the other one: its declared type is still wrong.

## Failed reads that look like nothing found (`engine/src/typescript/failures/`)

`nitpicker-engine failed-read-as-empty --out <file> --project <folder> --files <list>` starts at each read whose failure
becomes an empty value: `.catch(() => [])`, the second argument of `.then`, or a `catch` clause that returns, sets or
leaves an empty value and does nothing else except log. For each one it goes through the function as it runs when that
read has failed (`reads/follow/`): it keeps what each name is worth, takes the branch that the empty value decides,
follows both ways where nothing decides, and stops where a member of `null` is read, because the failure shows there
after all. What it meets on the way is an event: a change that ran, a change of each item that did not run, a claim of
success, a second read, or the empty value going to the caller. With several reads in one `try`, each one is taken as
the one that fails, the last one first. `reads/harms/` judges the events:

- a change of each item is skipped, and later code claims success after a removal, removes something else, marks
  something as done, or makes the thing that was to be replaced;
- something is made only because nothing was found, and the names say that it is what was looked for;
- a stored value is replaced with one that was built on the empty value, or with a new random one.

A function that hands the empty value on is a helper. The next round reads the files that name it and does the same at
its calls, through imports, methods, `new X()` and typed fields (`reads/links/`), for up to two helpers in a row. There
is one finding for each empty value, for the first use that goes wrong, with the function itself before its callers.

`calls/` tells from the names what a call does and to which thing, and `signs/` knows log lines, empty values, claims
of success and marks for done.

It stays silent for:

- a failure that is thrown on, answered as a failure, or told apart by a flag, a typed result or a `Map` that is asked
  whether it is null;
- caches, files, browser storage, bodies of requests, and what is `expired`, `stale` or left over from before;
- a second one that the store refuses (`calls/given.rs`, `calls/nature/`): made under the `id`, `path`, `ref`, `tag` or
  own name it was looked up by, in Kubernetes, with a revision (`_rev`), with a caught duplicate, with `onConflict` or
  another word for it (`HARMLESS`), or a thing that exists once by its name, such as a bucket or a fork. The `name` in a
  `where` or in a call of a repository is no such key, because a database refuses nothing unless it is told to;
- a call that never returns (`links/stopping.rs`): `redirect()`, `process.exit()`, `error()` of SvelteKit, a failed
  `assert`, a function of the project that only throws, or one that throws when its first parameter is empty;
- closing down what the program holds (`calls/nature/closing.rs`, `HANDLES`). Only the thing that is closed counts:
  `closePool(pool)` is left alone, `closeAccount(account)` and `client.tickets.close(ticket)` are not;
- removing what is there for a while only (`SHORT_LIVED`, `ON_SCREEN`);
- rows saved one by one (`repository.save(list)`), and `{ merge: true }`;
- skipped work that later code makes up for with a second look, or with a removal by a condition of its own
  (`deleteMany({ where })`, but not `revokeSession(currentId)`);
- a message that goes out because something was not found, unless the read asked whether it was sent;
- an answer that carries a warning beside the success;
- a message that is sent again where the failure is logged.

With `--accept log`, a read whose failure is logged or reported before the empty value is left out from the start, and
with `--accept report` only one that is reported to an error service (`signs/logs.rs`, `Told`): a sending method called on the service itself, or inside
a function given to it (`Sentry.withScope`). Breadcrumbs and `Sentry.logger` are logs. The values come from
`rules` in the config (`shared/project-rules/families/rule-choices.mts`).

It does not follow helpers of installed packages, functions that are given as values, and `if (!response.ok)`.

## Messages read again for every chunk (`engine/src/typescript/rescanned_stream/`)

`nitpicker-engine rescanned-stream-text --out <file> --project <folder> --files <list>` reads one TypeScript or JavaScript
file at a time, without types. It reports the assignment that adds a chunk to text or bytes which live longer than the
chunk (`+=`, `a + b`, a template, `Buffer.concat`, `concat`, a copy into a new array of both sizes), where all of it is
then read again for every chunk and the message can be long:

- its length comes from the data: a field of 32 bits or more, or `Content-Length`, compared with what has arrived;
- whole lines of it go to `JSON.parse`, and the stream is visibly a child process, standard input, a `node:net` or
  `node:tls` socket or a file stream, or a `stdout` or `stderr` that a type in the file declares as a stream; a line
  whose parsed value the code types as numbers and booleans only is short;
- all of it goes to `JSON.parse` for every chunk, for the body of a Node request or response, or for a local stream
  where it is emptied afterwards.

Names are resolved by symbol: a variable that holds a length, or a function of the file that returns or is handed
one, says nothing about another of the same name. A member of another object than `this` is
matched by the name of the object and its own, so `header.size` says nothing about `options.size`. A
number read with `Number`, `parseInt` or unary plus is a length only where the code that reads it names
`Content-Length` or runs only for it. A mask, a shift of 8 bits or more or `Math.min` with a small number leaves it
short. For text, functions of the file that the handler calls are read too, two calls deep.

It stays silent:

- where the chunk is tested first: `includes`, `indexOf`, `lastIndexOf`, `endsWith`, a pattern's `test`, its last
  element, or a count of bytes;
- where the length is remembered: the search stands behind a test of it, or in a branch or `case` that stores it and
  moves the state that chose the branch;
- where a limit of at most 1 MiB, or one the file does not show, stops, leaves or cuts: an `if` in either direction, a
  conditional, an assertion, a count that runs down, keeping the last part, or a function of the file that checks the
  text it is handed or answers whether it is too long;
- where one answer is waited for: a listener added with `once`, one that takes itself off, or one that leaves on a flag
  it sets or clears after reading, and a handler that reads one line and then empties the rest or closes the source.
  A listener taken off only where something fails does not count;
- where bytes are only collected: nothing cuts them, resets them or takes a part;
- in test files.

A stream handed on through another file is not followed.

## Work that goes on after its timeout (`engine/src/typescript/outlived_timeout/`)

`nitpicker-engine work-outlives-timeout --out <file> --project <folder> --files <list>` finds the places that stop
waiting for work after a time limit, and reports the work when the code shows the harm it then does. It resolves names
through imports, path aliases and the packages of the workspace, without types.

A wait is a `Promise.race` with an arm that a timer settles, a `new Promise` written by hand that a timer and the work
settle, `p-timeout` or `promise-timeout`, or a call of a function of the project that does one of these with the
promise or function it is handed. The finding sits where the work starts, not in the helper. From the wait the rule
follows what the timeout turns into, an exception or a value, through `try`, `finally`, `.catch`, tests on the value and
up to five callers. A timer that starts the work itself is a delay, not a limit. `data.harm` says what goes wrong and
`data.subject` which work does it:

| `harm`             | What the code shows                                                                                                                                              |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `taken-away`       | The connection, transaction or lock under the work is given back in the code that runs on the timeout.                                                           |
| `never-given-back` | The work is taking a connection of a pool, a lock or a new client, and nobody is there to close it when it arrives.                                              |
| `done-twice`       | A loop, a function that calls itself, or a retry package starts work again that sends, charges, queues or inserts, without a key or with a new key for each try. |
| `goes-on-paying`   | A loop of model calls, or one call that runs several steps with tools, goes on without a signal.                                                                 |

What a call does comes from a table of packages (`known/`): database clients and query builders, mail, payment, queue,
lock and model clients. A call of any other package, and a plain HTTP request, does nothing as far as the rule knows.
`require-http-timeout` reports `fetch` and `axios` requests without any limit; a request whose own limit is longer than
the wait is reported by no rule (#6552).

It stays silent where the work may be stopped or is waited for:

- a signal it is handed or reads that may come before the limit ends, or a flag that the timer sets;
- a call that closes, kills, destroys, discards or cancels something on the timeout, also through a function of the
  project that has such a name or that closes or releases what it is handed, a query of another connection that kills
  it (`KILL QUERY`, `pg_cancel_backend`), and a limit that ends the query first: `statement_timeout` or
  `query_timeout` of the pool, its `options` text or the query, or a `set statement_timeout` before it, in the helper
  that lends the client or in `pool.on('connect')`;
- a client that other code can still close, such as one that its module keeps in a variable, an answer that is used
  although it comes late, a second use of the promise, and a process that ends or shuts down.

It also stays silent where going on does no harm:

- reads, pings and health checks, and rows of audit and other log tables;
- a write that only comes after the caller was told that it failed: whether that is wrong depends on what the row means;
- writes that end the same however often they run, and a row that is looked up before it is made (`if (!existing)`)
  when the next try waits a while;
- an insert that the database refuses the second time: the row brings its own id, or sets every column of a unique
  index or key of its Drizzle table or of its model in the project's Prisma schema, or is an account with an email
  address;
- a chain of answers that only goes on when the model was cut off (`pause_turn`), or that the work stores itself, also
  through a write (`insert`, `save`, ..) on an object that the rule knows nothing about;
- a query that a `rollback` on the same connection waits for, also when that comes before the next try;
- work that nobody waits for in the first place, single model calls, and loops over models or providers that stop at the
  first good answer;
- Prisma transactions whose own limit ends before the wait does or is not shown, and other limits that matter and are
  not shown;
- retries that a test on the error decides, and an answer that says the work goes on.

It misses harm in two known forms: a `rollback` before the next try is believed without a `begin` before it, also when
both run on the pool instead of one client; and a loop over models or candidates that pays for each of them is taken for
a search when it has an early exit.

Test files, stories, configuration and generated files are not reported, and files over 400,000 bytes are not read.

What is found out about a value, function or export is remembered while a file is checked. A file that takes more than
four million steps is given up on without a finding, and no more than 200 other files are read for it. Files next to
each other share what was parsed.

A place that `nitpicker/timeout-abandons-operation` or `nitpicker/no-retry-without-idempotency` reports is left to that
rule (`shared/findings/overlaps/pairs.mts`).

## Graph searches that a loop repeats (`engine/src/typescript/unchanged_search/`)

`nitpicker-engine unchanged-search-in-loop --out <file> --project <folder> --files <list>` reads one TypeScript or
JavaScript file at a time, together with the modules of the project it imports, and reports a call in a loop where all
of these hold:

1. The function it calls, or one that hands on what it was given, searches a graph or tree: a recursion over the links
   of a node, a list of work that grows while it is read, or a climb from parent to parent. One
   pass over a list is not a search, and neither is following a single link.
2. The search gives the same answer on every turn. What the call is given and what the functions behind it read are
   traced to the objects they come from, and nothing the loop does may write one of these. A call whose code cannot be
   read may write everything, unless it is a built-in that is known not to. An `await` or a `yield` lets
   other code run, so it silences the loop too. A generator that the loop goes through runs between the
   turns, so what it does counts as part of the loop. So does a getter or setter of a class, when the type of its object
   is known.
3. The loop can take many turns and the graph can grow: lists and graphs written out in the code are small.
4. Many turns reach the call: no `return`, `break` or test in front of it lets only one or a few through.
5. The turns can share one answer: nobody changes it, keeps it as an object of its own, or compares it by identity.

A call is reported once, for the outermost loop for which this holds, and a call that contains it stands for both. The
`subject` of a finding is the text of the called function, so an exception stays valid when the arguments change.

The parts are the program in a small form of its own (`code/`), names, imports and types across files (`world/`), what
each value may be and what each function writes (`flow/`), which functions search (`search/`), and the conditions on the
loop (`judge/`). Tables that depend on each other only ever grow, so filling them ends, and answers are kept, so a chain
of functions that call the next one twice is read once.

Known limits:

- A library function whose code is not read, such as lodash `isEqual`, silences every loop that calls it.
- Loops that wait for something on each turn are not reported.
- A search written in the loop itself, not in a function, is not reported. Neither are passes over a list that repeat
  until nothing changes.
- A method that a class of another file overrides, or a function of an exported object that another file replaces, is
  read as it is written where it is declared.
- `get`, `find`, `push` and the like are taken for the built-in ones on an object whose type is not written down. Only
  `get`, `has`, `set`, `add`, `delete` and `clear` of what a function of a package gives are not.
- A getter or setter of an object whose type is not known is taken for a plain field.
- Test files, stories, mocks, declaration files and minified files are not looked at.

## Changes to what another module exports (`engine/src/typescript/imported_state/`)

`nitpicker-engine no-imported-state-change --out <file> --project <folder> --files <list>` reports, once per object in a
file, the first write inside a function to a value another module exports. A write is an assignment, `++`, `--`,
`delete`, `Object.assign` and its kind, or a method that changes an array, `Map` or `Set`. The object is found through
named, default, renamed and namespace imports, re-exports, path aliases and a local `const`.

The written value decides:

- an object or array literal, followed into the parts that it writes out itself;
- an instance of a class of the project: a declared field, not an accessor or method, not a Svelte `$state` field, and
  with no decorator other than one from `class-validator`, `class-transformer` or a module of the project that
  imports one of them;
- a class of the project: a declared static field.

It stays silent for a literal whose only property is `current` or `value` (a holder made for others to write), a call's result, a library class or one that extends it, a class that is made observable
(`makeAutoObservable(this)`, `@observable`), a `Map` or `Set` that is the export itself, another package of the workspace, a
computed step on the way, elements reached through a loop, writes while the module loads (also in a function called on the spot there), test helpers (`test-utils`, `test-helpers`, `*TestUtils`, `spec/`), start-up files (by the
default names of `no-module-level-mutable-state`), stories, tests, mocks and test set-up.

## Prices that become cents without rounding (`engine/src/typescript/unrounded_cents/`)

`nitpicker-engine unrounded-cents --out <file> --project <folder> --files <list>` starts at each product with a factor
of 100 and follows its value through variables, object fields, functions of the same file and the callbacks of `map`
and `reduce`, until it is rounded or reaches a cut, `BigInt`, an amount field of a payment service, a name that says
cents or an equality test. It needs no types. From each module that a file imports it reads which names are clients of a
payment service, functions that round, the constant 100 and fields that a schema, decorator or Drizzle table declares as
whole. It reads `Int` columns from `prisma/schema.prisma`.

Names decide what the value is. A money word makes it a price. A general word such as `total` counts only beside an owner
such as `order`, a target in cents or a payment. It stays silent for percentages, counts, values that are in cents
already, prices of small units, and a function inside the product that it cannot read and that does not say price.

It does not see a factor that depends on the currency, a helper in another file whose name says nothing about cents, or a
client that a file hands on through another module. A whole-number field declared by a schema counts for every value of
that name in the files that see the schema.

## Months added to a day the next month does not have (`engine/src/typescript/skipped_month/`)

`nitpicker-engine skipped-month --out <file> --project <folder> --files <list>` starts at each step by months:
`setMonth(getMonth() + n)`, also `UTC`, and `new Date(year, month + n, day)` or `Date.UTC` with the day of the same
date. It needs no types. `start/` answers which day the date can be: today, any day, 1 to 28, or not shown. It follows
variables, state, signals, fields and functions of the file. `after/` follows the result: whether the month or the whole
date is shown, the day is compared or set, the date filters a query, or it is saved. `judge/` names the use.

A due date, an expiry date and a helper that adds months are known by their names only, so these are the weakest uses.
A parameter that every caller of the project hands a day from 1 to 28 is silent. A year added to 29 February, a chosen
month set on today's date, and a step through a date library are not reported.

## Given values that are ignored as missing (`engine/src/typescript/ignored_falsy/`)

`nitpicker-engine ignored-falsy-value --out <file> --project <folder> --files <list>` finds a truthiness test or `||` on
a value from a caller: a request body, a procedure or resolver argument, a server action or a parameter of a function
that writes to the database. It reports where the value reaches a stored record, a search or a refusal and where `0`,
`false` or empty text can be meant. It needs no types. It reads zod and Mongoose schemas, class-validator classes,
TypeScript types and enums from the file and the modules it imports. What an imported file declares is kept by its path for
the run, so the files that import it share one reading; its syntax tree is not kept.

A declared limit decides first, then the declared type, then the name. A price, discount, stock, quantity or position
can be `0` by its name. Any other number needs a sign that `0` is a value: a limit that allows it, a default of `0`, an
enum with a member `0`, a schema comment that says what `0` means, or code in the file that compares the same name with
`0`, falls back to it or passes it to a call. A local counter or object of the file is no such sign. The declared type
`number` alone is no sign. Numbers and flags from an address, a form or a multipart body arrive as text and are left
alone. Ids, pages, limits, durations and a number called a type are never meant as `0` unless a limit allows it. Text
counts only in a change to a stored record.

It does not see a middleware for forms that the file does not import or name, a value handed through another module
before it is written, or a field whose meaning neither a declaration nor its name shows. A finding of
`strict-boolean-expressions` or `no-falsy-default` at the same place is kept.

## Request rules that never run (`engine/src/typescript/request_rules/`)

`nitpicker-engine skipped-request-validation --out <file> --project <folder> --files <list>` starts at the handlers of
the listed NestJS controllers, resolvers and websocket gateways. It takes each class that `@Body`, `@Query`, `@Param`,
`@Args`, `@Payload` or `@MessageBody` binds, and, in a `@MessagePattern` or `@EventPattern` handler without parameter
decorators, the first parameter, or in such a `@SubscribeMessage` handler the second. It follows fields into other
classes, through imports, files that pass names on, `extends`, and `PartialType`, `PickType`, `OmitType` and
`IntersectionType`. Where `ValidationPipe` stands before the handler (on it, on its controller or a class that one
extends, on the parameter, or for all handlers), it reports class-validator rules that the pipe never gets to:

- at a field whose class has rules and which lacks `@ValidateNested`;
- at a field with `@ValidateNested` but no `@Type`: the value stays a plain object, on which no rules are found. A
  GraphQL `@Field(() => Item)` does not build the class either. One object is fine with `enableImplicitConversion`, and
  both forms are refused with `forbidUnknownValues`;
- at a parameter that holds a list of a class with rules, because the type of the items is lost in the compiled code;
- at a parameter whose written type is gone in the compiled code: a type-only import, `Partial`, `Pick`, `Omit`,
  `Required`, `Readonly`, `A & B`, a union of classes, and `A | undefined` or `A | null` where the nearest
  `tsconfig.json`, with what it extends, turns `strictNullChecks` on, and no `tsconfig.app.json` or
  `tsconfig.build.json` on the way there says otherwise.

It reports where no pipe stands at all: a websocket handler without `@UsePipes`, a handler without a pipe in an
application that puts `ValidationPipe` on single handlers, the `NestFactory.create` or
`NestFactory.createMicroservice` call of an application that names no pipe and imports nothing that may bring one, and
each `connectMicroservice` call whose messages take over no pipe, or only one registered after it. A list is reported
for `ParseArrayPipe` also where no pipe stands.

A websocket handler is reported only when the `@nestjs/websockets` installed for its file is below 12, from which the
pipes of the application reach gateways (`nestjs/global-pipes-skip-gateways` in the table of library behaviours). No
missing pipe is reported where a file of the application calls class-validator, which may be for whatever class a
handler takes, nor anywhere when a file that may create an application cannot be parsed. A pipe registered after
`connectMicroservice` is reported only when `useGlobalPipes` is written once. Each finding carries `data.subject`, the place it is recognised by:
`Order.lines`, `OrdersController.create.0`, `application` or `messages`.

### Which application a handler belongs to (`engine/src/typescript/nest/`)

The module graph is a fact of its own, so that other rules can use it. `applications` reads the calls that create an
application or connect a microservice, and `modules::members` follows the root module through `imports` (also
`forwardRef`, `X.forRoot()` and `{ module: X }`, by the class `X`) to the classes named as `controllers` and `providers` and those they
extend. It does not read what a call adds while the application runs.

An application serves when the file that creates it calls `listen` or `startAllMicroservices`, or exports `handler`.
The only application, or the only one that serves, has the settings and pipes of every listed file. Each of several
serving applications has those of the listed files it imports. An application takes the handlers that its modules name,
because NestJS serves no other. If the only serving application's modules cannot be read, it takes every handler that no
other creating call names. They cannot be read when the root module or a module of the project on the way is not found,
the settings of `@Module` or one of its lists hold something computed, or a call or an object builds a module of a
class of the project. A module from a
package, such as `ConfigModule.forRoot()`, says nothing about the project's handlers. A handler that no application
names is judged by the settings of all pipes together and is never reported as without a pipe.

It stays silent for:

- a field with a decorator it does not know, such as one of the project's own, or with `@Transform`, `@IsString` or
  another rule for a single value;
- a field without any rule when a pipe has `whitelist`, or settings from a package or read at start-up, because the
  pipe may drop that field, and a field without `@Expose` under `excludeExtraneousValues`. It does not look inside such
  a field;
- a parameter, handler or controller with another pipe, a parameter with a second decorator or with an argument that is
  no text, object or function, and, on a handler whose decorators (or the files that declare them) name a pipe or whose
  controller extends a class it cannot read, every finding about the parameter itself;
- a class that takes fields from something it cannot read (a mixin, a package, a list of keys in a constant) or that has
  a class decorator other than those of NestJS, class-validator and class-transformer;
- a nested class that is stored (`@Entity`, `@Schema`, `@ObjectType` and similar), that is handed to a call or named in
  a file calling class-validator itself, or whose required fields include `id`, `_id` or `uuid` and another one with a
  rule, because it may stand for a stored object sent by its key;
- rules on a GraphQL input that only repeat the type in the schema, such as `@IsString`;
- a `connectMicroservice` call whose settings are not written out, or with a pipe set on its result.

A project's own pipe that calls class-validator counts as `forbidUnknownValues`. Tests, `e2e` folders and declaration
files are not read; `example` folders and JavaScript files count only for what they say about pipes. It does not see
`@GrpcMethod` handlers, generic base controllers, type aliases, `export type` in an index file, `Record`, `Map` and
`Set` fields, fields that hold a union, and classes of installed packages.

## Table of equal forms (`engine/src/equal_forms/`)

`engine/src/equal_forms/<language>.json` lists pairs of forms that give the same answer, the second one cheaper;
`engine/src/equal_forms/mod.rs` reads and checks the table for any language. A pair is data: `id`; `rule`, the rule
that reports it; `forms`, one or more `{ "slow", "fast" }` written as patterns of the language with `$NAME` holes,
as in custom rules; `where`, for every hole of the slower form the conditions that must hold (`[]` for none);
`place`, `repeated` to report only in a loop body or a callback that runs per element (default `anywhere`); `cost`,
for both forms the `lists` built and the `reads` (`one`, `until-answer`, `all` or `every-comparison`), where the
second form must be no worse in both and better in one; and `message`, which may use the holes. The language's
rules bring the enum of condition names they can check (`Condition` in
`engine/src/typescript/rules/equal_forms/conditions/` for TypeScript), so an unknown name, a hole without
conditions or a form that is not cheaper is an error when the table is read. A condition answers no when the file
and the compiler do not show the answer. The methods the faster form calls on a hole or a global must exist in the
project's library, which is read from the form itself. A new pair whose conditions exist needs a row and its test
cases, and no new code. `equal-forms.test.mts` runs both forms of every row on 4,000 generated inputs (order,
duplicates, `NaN`, `-0`, holes, missing lists, recorded effects, throwing callbacks), then drops each condition in
turn and expects a difference; the conditions that are about cost or types only (`not-short`, `reads-once`,
`no-narrowing`) are listed there. The two TypeScript rules on the table have no second implementation in the ESLint
plugin: their plugin rules replay the engine's findings and report nothing without it. Rust has one row in
`rust.json`, read by `engine/src/rust/rules/sort_keys/`, whose unit test sorts 2,000 generated lists with both
forms.

## Payment amounts from the request (`engine/src/typescript/payment_amounts/`)

`nitpicker-engine payment-amount-from-request --out <file> --project <folder> --files <list>` reads the listed files that
are not tests, and of those only the ones that name a payment call or import, also indirectly, a file that does. A
handler runs only when the names in it lead to a payment call or provider package. It
starts at each server handler (any function that takes `(req, res)` or a `Request`, Next.js route handlers, pages API routes and server actions, Express, Fastify, Hono,
SvelteKit and Nitro handlers, NestJS methods with `@Body`, `@Query` or `@Param`, tRPC procedures, and Netlify or AWS
Lambda handlers exported as `handler` on `exports`, `module.exports` or an ES export — including wrapped handlers such
as Middy — whose first parameter is `event`, destructures an HTTP event field, or carries an HTTP Lambda/Netlify
event or handler type, with `event.body`, `event.queryStringParameters`, `event.multiValueQueryStringParameters`,
`event.pathParameters`, `event.rawQuery`, `event.rawQueryString` and `event.rawUrl` as request data and
`event.requestContext` as platform data; handlers typed with non-HTTP events such as `SQSRecord` or generic
`aws-lambda` `Handler<T>` are left alone), follows what the
handler takes from the request through the project, and records each amount that reaches a payment of Stripe, PayPal,
Razorpay or Mercado Pago.

An amount is reported when the request shows that something is bought: the value is named like a price in the request
(`price`, `total`, `subtotal`, `cost`, `fare`, `fee`, `unit_amount`; the name of a local variable does not count), it
is computed together with a price the server stores, is an entry of a list, or the handler reads a property of the
request whose name holds one of these words: product, item, cart, order, booking, reservation, course, ticket, plan,
package, room, service, SKU or variant.

It stays silent when:

- the buyer may choose the amount (donation, tip, gift card, wallet, top-up, deposit, contribution, pledge, sponsor,
  gratuity, fundraiser, charity, tithe, zakat, bid, coffee, recharge, added funds, investment, a card reader), said by a route, a name, a text or a key of the payment call. The
  single word `bid`, a `...walletAddress` and a party's wallet such as `buyerWallet` are ids and addresses, not choices;
- the value is compared with something the server knows: a stored record, a literal it must equal, a list, a schema of
  literals, a zod `refine`, `superRefine` or `transform` that does so, a price used in a query's `where`;
- a price the server knows replaces it (a stored or constant price times the requested quantity or the length of a list
  is fine), also written into the request's own objects, or the amount is held between two bounds of the server;
- a value of the request is multiplied or divided by a whole number that is not a power of ten, which makes it a count,
  unless its name says it is a price or an amount;
- the route writes an invoice for someone else, told by its path (`invoices/create`, `invoices/new`);
- only staff or a signed caller can reach the handler (a role check, a secret, a signature), also where the route is
  registered;
- the value passes through code the rule cannot read, such as an unknown function, schema or middleware. Functions that
  only store or log it, and middleware that is not named after a price, an amount or an order, do not count;
- a limit of the interpreter is reached (24 nested calls, 60,000 steps for a handler), or a value grows past 64 places
  in the request or 2,000 parts.

It does not see Mollie, Square, Braintree or Paystack, amounts in cookies or headers, or the page that calls the route.
Java and Kotlin are not covered: the rule runs on the TypeScript engine.

Known limits:

- Remix `action` and `loader` functions are not read.
- A price that another service is asked about with `fetch`, answering yes or no, is still reported.
- A seller who charges on their own account (`stripeAccount`), or who is let in by a comparison of the user's type, is
  still reported.
- A donation that only an id such as `causeId` or a list of funds tells apart, and a top-up sold under a plan, are still
  reported. So are "pay what you want" and a prepaid card reload when nothing else says the buyer chooses.
- zod `.check(...)` and a checked schema handed to `.and(...)` or `.pipe(...)`, a comparison inside a tagged SQL text
  and a server total from an async generator are not read, so the value is still reported.

A finding sits on the amount property of the payment, or on the argument in the route when the route hands the value to
a function of the project that pays.

### Following values (`engine/src/typescript/value_flow/`)

This is an interpreter over the syntax tree that other rules can use. It loads modules with their imports and exports,
runs a function with values of the rule's choosing, follows calls between files of the project up to a fixed depth and
number of steps, and keeps for each value where in the request it came from and whether the server stored it. A rule
implements `Rules` to see calls, comparisons, unreadable calls and the names that are read.

## Rules that ask about types (`engine/src/typescript/rules/typed/`)

A rule asks the compiler through `Types`, which is in one of three states:

- **With the compiler.** Files of the TypeScript project, in the typed pass.
- **Deferring.** The untyped pass reads every file first, in parallel. When a rule of that pass asks a question that
  types would decide, its findings for the file are dropped and the file goes to the typed pass with a
  `deferred-rules=` setting that names the rule. A file whose findings no type can change costs no question.
- **Blind.** A file outside the project, or a run without a compiler. Each question has a fixed answer for "unknown",
  and the rule answers from names and imports: a call is a database, remote or message call by its receiver's name
  and the module that is imported from (`effects/callees/written.rs`), a list is a list by how it is written. When a
  typed rule is selected or the run has a compiler, the file also gets a `!types` row that says why it had no types.

A rule calls `asks_types()` where its answer depends on types; the call also marks the rule as one to defer. `is_blind`
and `is_deferred` are for the code that runs the passes. `Scopes::ask` gives `Default::default()` where nothing is
known, so a question has to be worded so that the default is the answer for "unknown", also when it is negated.

A rule that has nothing to say without types, such as `strict-boolean-expressions`, stays silent on such a file.

What an imported file exports is unknown to a rule when that file does not parse. The importing file is still checked;
the broken file has a `!parse` row of its own. When a rule has to resolve an import and the nearest
`tsconfig.json` does not parse, the file gets a `!parse` row that names the config, because no import can be resolved
without it.

**One program for the sessions of a call** (`typed/sessions/program.rs`, `types/held.rs`). With the linked compiler the
first session loads the project and the others ask the same program. A session has a checker of its own, and types,
symbols and signatures are numbered per checker, so every question that names one has to reach that session's checker
(`Direct::asked`). Asking another one reads objects it never made and crashes it, or changes findings. A compiler behind
a pipe has one checker for a program, so each of its sessions loads the project.

## What our own rules take for granted (`engine/src/typescript/rules/`)

What a rule reports is described for users in [the strict preset](../../typescript-strict-preset.md). These are the
decisions behind it that the names in the code do not tell.

### Database, remote and message calls (`effects/`)

One notion of such a call serves every rule that reads effects: a call is `database`, `remote` or `message`, and may
also be a `write`, `unsafe` (repeating it can write twice) or `cache` (a Redis command).

- **With types** the package decides: the one that declares the receiver's type, then the callee, then the callee's
  type alias (for a declaration of the project the alias comes first, so Sequelize's
  `declare getCustomer: BelongsToGetAssociationMixin<C>` is a query). A Prisma client generated into the project's own
  source is known by the `output` folder of a schema above it or by the first 20 lines of the file. An import of
  `@prisma/client/runtime` is no such sign, since application code takes types from there.
- A database or remote call counts only when its result has a callable `then` or its last argument is a function. The
  exceptions are Node's network modules, the synchronous SQLite drivers and the publish methods of the brokers.
- A query builder also has to run the query there: awaited, returned, collected or ended by a method such as `execute`.
- **Without types** the import decides, then the receiver's name. Such a guess counts only where it is written: only
  effects that a type or an import proves travel through helper functions.
- **Helpers** are followed at most four calls deep. The summary at each depth starts from the one a level shallower, so
  a tag keeps its shortest path, recursion never repeats a helper, and the result does not depend on the order of the
  files. A callback counts only when it runs during the call it is passed to.
- A member of an interface or abstract class has the effects that every implementation has. Test files are no
  implementations.
- `unsafe` needs proof: an argument that is not written out counts as having the key that makes a repeat harmless.

### Loops and collections

- A call is not reported in a loop that it always leaves, for a part of the list (a chunk, a `slice` that moves along),
  for a numbered page or a cursor, in a worker loop that ends on a stop signal, or as another attempt at the same call.
- Whole-collection limits: a constant that no limiter reads is not a bound (`fan_out/`).
- `unbounded-fan-out` leaves `Promise.any` and `Promise.race` alone, because bounding them changes what they return.
- `no-lazy-relation-in-loop` reports proven cases only: a fetch plan that is not a literal counts as one that loads the
  relation. It follows one helper.

### Transactions, locks and retries

- A range from `begin` to `commit` ends at an end marker in a branch only for the calls in that branch, so a guard
  clause that rolls back and returns does not end it for the calls after it (`held_scopes/`).
- A transaction has to show a database call of its own. A lock needs no such proof.
- `no-dual-write` judges a function as a whole, not per branch, and leaves out a relay that publishes stored rows and
  marks them as sent.
- `client_retries/` asks for each kind of failure whether the outer retry repeats it. A test that does not read the
  failure (`attempt < 3`) leaves both branches open. One that reads it in a way the file does not show ends the reading,
  and the failure then does not count as repeated. A retry that repeats only overload answers is left alone.
- The rules for related writes (`orm_sites/`, `transactions/`) know the table behind a builder chain and try only the
  ORMs that the project depends on. The effect tags above can't give a table, which is why both exist.

### Names and declarations

- `no-service-locator` decides by where the called method is declared, never by its name, so a method that is only
  called `get` does not match. Its finding names the file of the lookup and no line, so that edits above keep the
  finding's identity.
- `exhaustive-union-predicate` tells a union of the project from one of a library by where the alias, or an annotated
  declaration of the subject, is written.
- `no-unmapped-exception` follows the functions a handler calls four levels deep, at most 200 of them.
- `no-unhandled-void-promise` judges a method by the declaration that the compiler resolves, so a subclass override
  that can reject is not seen.
- `require-error-listener` counts an argument of a project function as handled when that function listens for `'error'`,
  up to three helpers deep. Without types, a value handed to a function of the file, a relative import or a `this`
  method counts as handed over.
- `timeout-abandons-operation` skips the calls that `require-http-timeout` recognizes as HTTP clients, since that rule
  reports them or accepts their deadline.
- `no-sync-node-api-in-async` has no exemption for work that is moved off the main thread: the allowed forms
  (`fs/promises`, `promisify`, a worker file) leave no synchronous call in an async function.
- `no-unguarded-deleted-items` follows a flag from five uses on, when 80% of them check it.
- `no-task-outliving-resource` does not see the forms listed in the strict preset; they need a data-flow pass.

## Fixes and suggestions of our own rules

A rule writes the change it offers beside its finding, as edits of byte ranges (`support/fixes/`). The code that builds
them is in a `fixes/` folder next to the rule. `--fix` and `suggest` apply what the engine wrote.

- A change that needs types asks for them last, after every check that syntax can decide. In a blind file, or where the
  compiler has no answer, the finding stays and nothing is offered.
- A finding is never held back because its change cannot be written.
- `--fix` runs the engine with the project's compiler. Without one (no native compiler for the
  platform) the rules still report, but the changes that need types are left out.
- `reusable-object-per-call` moves a formatter to the module only when its constructor cannot throw. The engine knows
  that from tables (`value_caches/reuse/hoist/`), not by running the constructor, so it offers nothing for a few rare
  forms the constructor takes: `-x-` and `-t-` parts of a locale, options of another type than documented
  (`minimumFractionDigits: '2'`), a `roundingIncrement` other than 1, and an option written twice.
- `no-mutating-method-in-domain` offers no change: the only call it could rewrite was one through a quoted name on a
  new array, such as `[...xs]['sort']()` (#3495).

## Tables built again for every item (`engine/src/typescript/rules/value_collections/costly_forms/tables/`)

`no-costly-collection-form` reports a `Map`, a `Set` or a grouped object that is made again for every item from a list
that stays the same.

- What counts as a table: `new Map`, `new Set`, `Map.groupBy`, `Object.groupBy` and `Object.fromEntries`, made from one
  list, with steps such as `map` or `filter` in between. It must only be searched (`get`, `has`, a read by key). One
  that grows or is handed on is state of its own.
- When it repeats: in a loop or an iterating callback, or in a function of the file that is called there, also through
  up to 20 functions in between. The callers are remembered, so a function is judged once however many ways lead to it.
- What must stay the same: every parameter and every name of the code around that the table is made from, and what the
  functions of the file read that filter or map its items. A list that any of its names replaces, hands to a function
  that changes it, or calls a method of that is not known to only read (`READING`), is a new list for the next item.
  So is one whose owner has such a method called (`store.load()`), is written by `Object.assign`, or is given to a
  function of another file for its effect alone. A member of `this` or of a global object, `Math.random()` and a
  member that a `while` loop waits for are never known to stay the same.
- Lists that are short for certain are left alone, and so are loops with a fixed number of turns.

`Effect.map`, `Option.flatMap` and the like (`SINGLE_VALUES`) run their function once, so they are no loop for any rule
that asks for the role of a callback. A loop around such a step still repeats what is in it.

It does not follow a function that another file calls in a loop.

## Lists that a name, a member or a result holds (`engine/src/typescript/rules/support/declared/arrays/`)

`no-partial-output-assertion` accepts `toContain` on a list. Without type information it follows the subject to the
place that says so: a stated type, a literal, or a function's stated or returned value, in this file or in one it
imports. The way from the subject to the list is kept as steps (a member or an item), so `report.rows[0].ids` is looked
up in the type of `report`. It reads interfaces with what they extend, joined types, `Record`, index signatures, and the
built-in types whose members stay the same (`Partial`, `Pick`, `Readonly` and so on). A type assertion counts for what
it states, else for the value under it. Both sides of `??` and `||` must be lists.

`Omit` and `Pick` hide the members that their written keys leave out. When there are several places to look (the types
an interface extends, an assertion and its value), one that fails leaves no trace for the next (`tried`).

A `let` keeps the type of its first value in TypeScript, so it counts as the list it starts as. In a JavaScript file a
variable that is set again may hold anything and is reported.

Lines of a text are not a list here: a function that splits text for the member that is asked for, also through other
names, is still reported, whatever its stated type is. An `export * as name` is not followed.

## Convention evidence (`engine/src/typescript/rules/convention_evidence/`)

`typescript-convention-evidence --requests <file> [--out <file>]` reads JSON lines `{file, text, measures}` and answers one JSON object for
each line, in the same order, with one list of texts for each measure asked: `assertion-helpers` (`use:<name>`, `def:<name>`),
`blank-lines` (`padded` or `compact`, at most one), `jsx-quotes` (`double` or `single`), `jsx-brackets` (`newLine` or `sameLine`),
`route-auth` (listed in `rules/route_auth/evidence.rs`) and `table-reads` (`read:<table>#<n>`, `guard:<table>:...#<n>`). A file that
does not parse gets `{}`. The blank lines are the same boundaries as the spacing rule's (`rules/spacing/`), the routes the same as
`no-route-without-auth`'s and the reads the same as the soft-delete rule's, so a convention and its rule cannot disagree about what they see.

`files-with-words --request <file> [--out <file>]` (`engine/src/file_words.rs`) answers which of the listed files hold one of the words of
a group. A file that cannot be read is in every group.

## Partial cloud batch failures (`engine/src/typescript/rules/cloud_batches/`)

`no-ignored-cloud-batch-failure` uses the operation table in `sdk.rs`: package, client export, command export
and failure fields. The AWS SDK v3 services return item failures in a successful response. This service-level
contract does not need a client-version range; the SDK operations and their output shapes are fixed by the named
exports. The TypeScript and JavaScript production presets share the same engine rule.

`imported` resolves ESM named and namespace bindings through scopes and constant aliases, so a shadowed name or
an unrelated `send` is not an SDK operation. Receivers are local constructions, imported SDK parameter types, or
`DynamoDBDocumentClient.from` with a known DynamoDB client. `stable.rs` traces at most 64 bindings and rejects
writes, custom middleware, unknown escapes and constructor/prototype customizations. These can turn partial
failures into thrown errors; inspecting only the original constructor would reject correct wrappers. A client
passed to SDK deletion waiters also escapes, so independent postcondition checks stay silent.

`responses.rs` follows discarded values, local aliases, awaits and request-error-only `catch` results. At most
32 aliases and 128 steps are followed; exceeding either budget leaves the call unknown. Only no reads or HTTP
`$metadata` reads prove the failure output was ignored. Every other property read is unknown: a caller might
compare successful-item counts against the input. Returned values, calls that receive the response, rest patterns,
callbacks, and `then` or `finally` handlers also stay silent. A `finally` handler can verify the postcondition
independently even though it receives no response. No fix is offered because retry policy and failure reporting
belong to the application.

The proof pins two real discarded DynamoDB responses, a real forwarding wrapper whose response is dropped by a
seeded patch, and an S3 example that waits for deletion. No project code is executed. SDK-specific Java and Rust
ports need separate identity and exception evidence (#7139), particularly Java S3 aggregate exceptions.
