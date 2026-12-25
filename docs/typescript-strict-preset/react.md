# React

Part of the [TypeScript strict preset guide](../typescript-strict-preset.md).

The React scope turns on when `react` is in the analyzed project's `dependencies`,
`devDependencies`, `peerDependencies` or `optionalDependencies` (so a component library that only
declares React as a peer gets the React rules and PascalCase components), or when `nitpicker.config.json` sets
`"react": { "enabled": true }`; `"enabled": false` turns it off whatever `package.json` says. A
published package (not `private`) that declares `react` in `peerDependencies` is checked against the
lowest React major its range admits, not the installed one, so rules that only apply from React 19
(`no-forward-ref`, `no-context-provider`) stay off while it still supports React 18. A
project without React gets none of the rules below and no change to the rules above. The scope covers
production source under the source roots (every extension the preset lints, `.jsx` included); the test rules at the
end of this list cover test files. Each rule names the allowed form in its message and, where it can flag legitimate code, says
to add an exception for the rule in `nitpicker.config.json`. An exception that names a React rule is skipped while the scope is
off (a PR that adds or removes React keeps linting on both sides); a misspelled rule is still an error.

- **Browser globals by name** (`no-restricted-globals`). Outside a React Native app the scope
  declares the browser globals for source and test files, so the confusing ones (`event`, `name`,
  `status`, `length`, `close`, `open`, `top`, `parent`, `origin` and the rest of the standard
  confusing-browser-globals list) are restricted wherever those globals apply, `domain/` aside:
  `onPick(name)` with no `name` in scope is a missing parameter, not `window.name`. Write
  `window.name` when the global is meant; otherwise take the value as a parameter
  (`onClick={(event) => ...}`) or declare it. A project without React whose tests run in jsdom or
  happy-dom (through the runner's environment, an environment comment, or a global DOM registered
  for Mocha or `node:test`) gets the same globals and the same restriction for the production files
  those DOM tests import, followed through relative imports; the rest of its production code, such
  as a Node server, keeps Node's globals, so `document` there is still an error.
- **Function components only** (`react-x/no-class-component`). Class components are flagged; error
  boundaries, which React only supports as classes, are allowed. The "classes only for `Error`
  subclasses" ban leaves classes that extend `Component` or `PureComponent` to this rule in a React
  project, so each class gets one message.
- **Rules of hooks and exhaustive dependencies** (`react-hooks/rules-of-hooks`,
  `react-hooks/exhaustive-deps`), both as errors. A dependency that is left out on purpose needs an
  exception for `react-hooks/exhaustive-deps`.
- **No derived state in effects** (`nitpicker/react-no-effect-derived-state`). A state setter called
  in the body of a `useEffect` or `useLayoutEffect` callback, whose dependency array is not `[]`, is
  flagged: compute the value during render (`useMemo` when it is costly). Each case has its own
  message: a setter given a fixed value (`setDraft('')`, `[]`, `{}`, `undefined`) on a dependency
  change is a reset, so render the component with that prop as its `key` (`<Form key={userId} />`);
  a setter fed from `localStorage` or `sessionStorage` reads the store during render with
  `useSyncExternalStore`.
  The hooks are resolved through their `react` import (`import { useEffect as onEffect }` and
  `import * as R from 'react'` count; a hook of the same name from another module does not), and
  the setter can be `const [x, setX] = useState()` or `useState()[1]` kept in a variable. A function
  declared in the effect body and called there synchronously counts as the body. Setters called from
  other nested callbacks (a subscription, an event handler, `.then`, after an `await`) are not
  flagged, and neither is `[]` (the mounted-flag pattern) or a function declared outside the effect.
  Subscribing to an external store (`matchMedia`) is better written with `useSyncExternalStore`;
  measuring the DOM in `useLayoutEffect` is the usual legitimate exception.
- **No data fetching or async work in effects** (`nitpicker/react-no-effect-data-fetching`).
  `fetch` (also `window.fetch` and `globalThis.fetch`), `axios`, `ky` and `new XMLHttpRequest`
  in work the effect itself does are flagged: use a data-fetching library (TanStack Query
  `useQuery`, SWR `useSWR`) or the framework (a route loader, a Server Component). Beyond the
  names, async work is flagged when its result flows into state: a state setter (`setX`) called
  after an `await`, inside a `.then` callback or passed to `.then` (`load(id).then(setUser)`). It is
  reported once per effect, at its first async step. The effect's own work is its callback, a
  helper or IIFE declared in it and called by it, and the callbacks it hands to `setTimeout`,
  `setInterval` or `requestAnimationFrame`; a handler the effect only registers
  (`addEventListener('pagehide', ...)`, where a `keepalive` beacon belongs) is not. A promise whose
  result stays out of state is syncing with an external system and passes: an animation
  (`animate(scope.current, ...)`), `void changeLanguage(locale)`, `void ref.current?.play()`. The
  rule needs no type information. The message names the form for each kind of work: data through
  `useQuery` or a route loader, an action (a save, a clipboard write) in the event handler that
  causes it, a redirect by rendering `<Navigate />`.
- **No effect without dependencies that sets state** (`nitpicker/react-effect-needs-dependencies`).
  `useEffect`, `useLayoutEffect` or `useInsertionEffect` called with only a callback runs after
  every render; when the callback calls a `useState` setter, a `useReducer` dispatch, a `set*`
  function from a hook result or a `set*` prop, each run renders again (a filter reset on every
  keystroke, a loop). List what the effect reads (`}, [filter]);`) or `[]` to run once. A setter
  call under an `if`, ternary or `&&` (a guard that stops the loop), a `useLayoutEffect` that
  measures a ref, an effect that only reads, or touches refs and the DOM, an async callback, and a setter inside a nested function (a timer, a listener, a cleanup)
  are left alone; `on*` callbacks are reported by `nitpicker/react-no-effect-event-handling`.
- **No initial value built on every render** (`nitpicker/react-no-eager-initial-value`).
  `useState(getTimes(range, now))` and `useRef(new Runner())` evaluate their argument on every
  render and keep only the first result; a runner, worker or subscription is created and thrown
  away each time, which also breaks under StrictMode. Write `useState(() => getTimes(range, now))`,
  or `useRef<Runner | null>(null)` filled on first use. Only a `new` of a class that is not a
  built-in (collections, `Date`, `Error`, `Promise`, `AbortController`, `URLSearchParams`) and a call
  whose name says it does work (`parse*`, `compute*`, `build*`, `create*`, `generate*`, `load*`,
  `read*`, `init*`, `JSON.parse`, `structuredClone`, `localStorage.getItem`, `crypto.randomUUID`) are
  reported; getters, `t(...)`, `Promise.resolve`, array methods, type conversions, hook calls and
  `Date.now()` are left alone. The same rule reports `createBrowserRouter`,
  `createMemoryRouter`, `createHashRouter`, `createStore`, `configureStore` and `new QueryClient()`
  called in a component or hook body outside `useState`, `useMemo`, `useRef` and any `if`,
  ternary or `&&` guard, since each render builds a new one (not in an async component or a
  `*.server.*` file, where each request builds one); `react-x/no-create-ref` reports
  `createRef()` in a function component.
- **No answer shown without checking that it is the latest one**
  (`nitpicker/react-no-out-of-order-response`). `onChange={(e) => search(e.target.value)}` starts a
  request for every change, and the answers can arrive in another order: when the one for "be" comes
  after the one for "berlin", the list shows results for an earlier value. Reported when `onChange`,
  `onInput` or `onChangeText`, directly or through functions of the same file, awaits a request made
  from the event's value (`fetch`, `axios` or a client's `get`) and a `useState` setter gets what
  came back. Abort the previous request, or keep a number in a ref and compare it before the setter.
  Not reported when something may already keep old answers away: a condition that reads anything that
  can have changed since the request, a ref, a signal, a request number or a lock, options built
  somewhere else, a setter that takes an updater or also stores the value, a state that is compared
  with something, a control that can be locked or waits between changes, a call in a timer. Requests
  made in another file and `.then(...)` callbacks are not checked.
- **No state update built from a stale value** (`nitpicker/react-no-stale-state-update`). A
  `useState` setter given an array, an object or arithmetic that reads its own state
  (`setItems([...items, tag])`, `setForm({ ...form, dirty: true })`, `setPage(page + 1)`) uses the
  value of the render that created the function. After an `await` in the same function that value
  can be old, so an update made while the function waited is overwritten; and a second call of the
  same setter in the same block overwrites the first, because the state does not change until the
  next render. Pass an updater, which receives the current value:
  `setItems((current) => [...current, tag])`. Only an `await` that certainly ran counts: one
  outside any `if`, ternary, `&&`, `switch`, loop, `catch`, labelled statement or optional call
  (their conditions included), and inside a `try` only one in its first statement. A call inside a
  `catch` or a nested function is left alone, and so is a call inside an effect whose dependency
  array lists the state (the effect runs again when it changes). A setter given a literal, a
  fetched value, a method call or an updater function is not
  reported. The rule needs no type information.
- **Pure state updaters and reducers** (`nitpicker/react-pure-state-updater`). The function passed
  to a `useState` setter and the reducer of `useReducer` (inline, or a function declared in the
  same file) may run more than once, twice under StrictMode, and must return a new value. Inside
  them the rule reports a call of a state setter or a `dispatch` (the inner update repeats), a prop
  callback called as a statement (`onChange(next)`, `props.onChange(next)`: the parent is told
  twice, during render), and a change to the previous state in place: an assignment, `delete`,
  `++` or `--` on a property of the parameter (`state.open = true`), and a mutating method when the `useState`
  call or the reducer's parameter type shows the kind of value (`push`, `pop`, `shift`, `unshift`,
  `splice`, `sort`, `reverse`, `fill`, `copyWithin` for `useState<string[]>(...)` or
  `useState([])`; `add`, `delete`, `clear` for a `Set`; `set`, `delete`, `clear` for a `Map`).
  Compute the next value first, then call each setter and callback in the handler:
  `const next = [...items, item]; setItems(next); onChange(next);`. A parameter that is first
  reassigned to a copy, calls inside a nested function, Immer (`useImmer`, `useImmerReducer`,
  `produce(...)`), setters that do not come from `useState` (`setSearchParams`) and a method call on
  a value whose kind the `useState` call does not show (`current.add(1, 'month')` on a date) are
  left alone. The rule needs no type information.
- **No `use` of a promise created in the same render** (`nitpicker/react-no-uncached-use-promise`).
  `use(promise)` suspends, and React renders the component again when the promise settles; a
  promise created in that render is a new one each time, so the component never finishes or sends
  the request again on every render. Reported as the argument of `use` from `react` (directly, or
  through a `const` of the component body): a call of an `async` function declared in the same file
  or exported by a project module the file imports, an inline async function called in place,
  `new Promise(...)`, `Promise.all`, `allSettled`, `race` or `any`, and a `.then`, `.catch` or
  `.finally` chain. Create the promise outside render: pass it in as a prop (from a parent, a route
  loader or a Server Component) or wrap the function in `cache`. A promise from props, context,
  `useMemo` or `useState`, a function whose declaration is not `async` or is not found, and an
  async component are left alone; `use(fetch(url))` is reported by `react-x/purity`. A Server
  Component may create the promise it reads, so in a package that depends on a framework with
  Server Components (`next`, `waku`, `@vitejs/plugin-rsc`, `react-server-dom-*` and others) or has a
  `'use client'` file, only a file with `'use client'` or a component that calls a client hook
  (`useState`, `useEffect`, `useRef`, `useContext`, ...) is checked.
- **No navigation, document listener or title write during render**
  (`nitpicker/react-no-render-side-effect`). In the body of a component (a capitalised function that
  renders JSX) or a custom hook (a `use*` function that calls a hook), outside nested functions and
  also under an `if`, `&&` or a ternary: a call of the function returned by `useNavigate()`, `push`,
  `replace`, `back` or `navigate` on the result of `useRouter()` or `useHistory()` (hooks imported
  from React Router, Next.js, TanStack Router or Expo Router), `addEventListener` on `document`
  or something reached from it (`document.body`), and an assignment to `document.title`. Render runs
  more than once and for renders React throws away, so the router ignores or repeats the call and a
  listener is added per render and never removed. Navigate in the handler or effect that causes it
  or render a redirect (`<Navigate to="/login" />`, `redirect()`); add the listener in `useEffect`
  with a cleanup; set the title in `useEffect` or render `<title>`. Async components,
  `*.server.*` files and methods destructured from the router (`const { push } = useRouter()`) are
  left alone. `react-x/purity` reports the other work started in render:
  `setTimeout`, `setInterval`, `requestAnimationFrame`, `fetch`, `window.addEventListener`,
  `new WebSocket(...)`, observers and storage.
- **Server and client render the same markup** (`nitpicker/react-no-hydration-mismatch`,
  report-only, only in a package that depends on `next`, `@remix-run/react`, `gatsby`, `vike`,
  `vike-react`, `@astrojs/react`, `waku` or `@tanstack/react-start`, or that depends on `react-dom` and
  imports `hydrateRoot` from `react-dom/client` in a source that is not a test or story). A ternary or `&&` that a
  component renders (a JSX child or the value it returns) whose test checks `typeof window`,
  `document`, `navigator`, `localStorage`, `sessionStorage` or `matchMedia` (also `typeof
globalThis.window` and `'window' in globalThis`, a module-level
  `const isBrowser = typeof window !== 'undefined'` made only of such tests joined by `&&`, `||` or `!`,
  and a project hook such as `useIsClient()` whose every `return` is such a test) renders one thing on
  the server and another in the first client render: React reports a hydration mismatch and renders
  that part again. The same holds for the initial value of `useState` (a value or a lazy initializer)
  and the factory of `useMemo` when such a test decides the value (a returned value, or the test of an `if`
  that returns) and the value is rendered (a JSX child, or an attribute of an HTML element other than an
  event handler, `key` or `ref`). A file named directly in `dynamic(() => import('./file'), { ssr: false })`
  (with `ssr: false` written in the call) never renders on the server and is not checked.
  Render the same output on both and switch after mounting: `useSyncExternalStore(subscribe,
getSnapshot, () => serverValue)` or state set in an effect. Not reported: a branch that renders a
  portal (`createPortal`), a value in an attribute (`menuPortalTarget={...}`), an element with
  `suppressHydrationWarning`, a local variable named like a browser global, branches that all render
  nothing (`null`, `false`, `undefined`), tests in effects, handlers and nested functions, and a branch inside
  another conditional branch (the outer condition may already be client-only, such as data fetched
  after mount). Files that a file loaded with `ssr: false` imports are not followed; mark such a finding as an
  exception.
- **No double-escaped i18next values** (`nitpicker/react-i18next-escape-value`, needs
  `react-i18next` in `package.json`). A `t(...)` call (from `useTranslation()`, `i18next` or
  `i18n.t`) or a `<Trans values={{ ... }}>` that passes interpolation values and whose text React
  renders (a JSX child or attribute, directly or through one variable) shows `&`, `<` and quotes
  as `&amp;` and `&#39;`: i18next escapes the value and React escapes the text again. Set
  `interpolation: { escapeValue: false }` once where i18next is initialised (react-i18next
  escapes through React), or pass it in the call. Nothing is reported when any source file of the
  package sets `escapeValue: false`; `count`, `context` and other reserved options, literal values,
  numbers and values formatted as numbers or dates (`toLocaleString`, `Intl` formats, arithmetic),
  `dangerouslySetInnerHTML` and text that does not reach JSX are left alone.
- **No literal DOM id in a list component** (`nitpicker/react-no-literal-id-in-list-component`).
  A component rendered once per item (inside a `.map`, `.flatMap` or `Array.from` callback in the
  same file, or in another file of the package that imports it by name or as the default export)
  that gives an element a literal `id` which a `htmlFor`, `aria-labelledby`, `aria-describedby`,
  `aria-controls`, `aria-owns`, `list` or `form` attribute, `getElementById` or `querySelector('#...')`
  in the same component names: every copy repeats the id, so a label points at the first row's
  control. Use `useId()`, an id built from the item (`${prefix}-${item.id}`) or one passed in by the
  parent. A component that takes an index prop but is never found in a list is not reported, and neither
  is one rendered under a `switch` case or an `===` branch inside the callback (a dispatch map
  where each component renders once).
- **No mutation that drops failure** (`nitpicker/react-mutation-drops-failure`). A React Query
  mutation (`useMutation`, `api.x.useMutation()`, or a hook imported from a project file that wraps
  `useMutation` without handling failure itself) whose `onSuccess` is passed in the hook or the call
  options while `onError` is passed nowhere and the component never reads `error`, `isError`,
  `status` or `failureReason` from it: when the request fails nothing is shown. The call or the hook
  options are reported; pass `onError: (error) => toast.error(error.message)` or show `error`. A
  `mutateAsync` call inside a `try` with a `catch`, followed by `.catch(...)` or `.then(...)`, or whose
  promise is returned is left alone, and so is a project whose source sets `MutationCache` `onError`
  (or `defaultOptions.mutations.onError`). `throwOnError` and a `meta` option count as handling
  failure. Hooks from packages and tuple results (RTK Query, Apollo)
  are not read.
- **No prop callbacks called from effects** (`nitpicker/react-no-effect-event-handling`). An
  effect that calls a prop callback (`onSave(value)`, `notify(value)`, `props.onChange()`, one
  destructured with `const { onChange } = props`, also renamed as `{ onChange: report }`, or one
  held in a ref, `const latest = useRef(onChange); latest.current(value)`) reacts to a change
  instead of to an event: call the callback in the handler that causes the change. Any prop of a
  component counts, whatever its name; a custom hook's parameters count when named `on*`. An effect with no
  dependency array runs after every render and is reported too. A call inside a nested function (a
  subscription, a timer) and an effect with `[]` are left alone; an effect that synchronizes with
  an external system needs an exception.
- **No fresh props on a `memo` component** (`nitpicker/react-no-unstable-memo-props`). `memo` skips a
  render only when every prop is the same value as last time. A component made with `memo(...)` or
  `React.memo(...)` and no comparison function (declared in the same file, or exported by a project
  file the file imports, also through `export { Row } from './row'`) that is rendered, in a
  component body or in a `.map`, `.flatMap` or `Array.from` callback there, with a prop written as
  an object or array literal, a function, a `.bind(...)` call, a JSX element, a list worked out
  there (`Object.keys`/`values`/`entries`/`fromEntries(...)`, `.filter`, `.map`, `.flatMap`,
  `.toSorted`, `.toReversed`, `[...list].sort()` or `.reverse()`) or a branch of `??`, `||` or
  `? :` that is one of those, or with a `const` or function declared in that body to one of them,
  cannot skip a render while that value is new. `slice` and `concat` are not read, because text has them too. For an empty list in a
  branch, such as `tags ?? []`, the advice is to keep the empty one at module level. A fallback
  on a value that comes from a `use*` call, such as `data?.items ?? []` after
  `const { data } = useQuery()`, is missing only while loading and is not read, unless it follows a
  lookup by a key that changes. One finding
  per element names each such prop and its stable form: a constant at module level or `useMemo` for objects, arrays
  and elements, `useCallback` for functions. Inside a list callback, where hooks cannot be called,
  the message says to pass the item and a stable handler or to move the row into its own
  component. `key`, `ref` and `children`, an element with JSX or `{expression}` children, a prop
  followed by a spread, an element built in an event handler, effect, `useMemo` or helper
  function, an `async` (server) component, a component with no parameters and no hook call (it
  never renders again by itself), a `memo` with a comparison function, components from packages
  and a project that lists `babel-plugin-react-compiler` or `react-compiler-runtime` in an
  enclosing `package.json` (the compiler memoizes the values) are not reported.
- **No effect dependency a hook rebuilds on every render**
  (`nitpicker/react-no-unstable-hook-dependency`). A `useEffect` or `useLayoutEffect` that lists a
  value taken from a custom hook of the project (the whole result, a destructured property or an
  array element) runs after every render when the hook returns a new object, array or function each
  time: the hook's every `return` is a literal, a function, or a call of a project function that
  only returns such values, followed through imports and re-exports. It is reported only when the
  effect also acts on the outside: sets state, calls `fetch`, `sendBeacon`, `.then`, `.send`,
  `.subscribe`, `.addEventListener`, `.pushState`, `.replaceState`, or `push` or `replace` of a
  `router`, `history` or `navigation`. An effect with a condition that reads a state or ref value
  the effect writes itself, hooks from packages, `async` hooks, values the hook memoizes and projects with the React
  Compiler are not reported.
- **No store selector that returns a new value** (`nitpicker/react-no-unstable-selector-result`).
  A selector written inline, or declared in the same file as a `const` or function, that returns an
  object or array literal, `Object.keys`/`values`/`entries`/`fromEntries(...)`, the result of
  `.filter`, `.map`, `.flatMap`, `.toSorted`, `.toReversed`, `[...list].sort()` or `.reverse()`, or
  a branch of `? :` that is one of those, or the fallback of `??` or `||` after a lookup by a key
  that changes (`byId[id] ?? []`, `byId[id]?.tags ?? []` or `byId.get(id) ?? []`, new on every call
  while the entry is missing; a fallback after a plain path, a written or constant key or a
  function call is not read, because it often never runs; an empty list or object literal in a
  branch or early return is a guard for a missing value and is not read either), passed alone to react-redux `useSelector` (also a typed hook made
  with `useSelector.withTypes()` or `TypedUseSelectorHook`), to a hook made with Zustand `create`,
  or as the second argument of Zustand `useStore(store, selector)`. With react-redux the component
  renders again after every dispatched action; Zustand 5 throws "Maximum update depth exceeded" and
  Zustand 4 renders on every store change. Select each value with its own call; with react-redux
  use `createSelector` or pass `shallowEqual`, with Zustand wrap the selector in `useShallow(...)`.
  The hook must be named `use*` and is resolved through its import to the project file that
  creates it (re-exports are followed), so a `createWithEqualityFn` store, a hook wrapped by a
  helper, a hook from a package, a call with an equality argument, a selector from another file
  and one that returns a stored value or a primitive (`find`, `length`) are not reported. `slice`
  and `concat` (a string result is a primitive) and `sort` on the stored list (the same array) are
  not treated as new values.
  The rule also reads the function given to react-redux `connect` as `mapStateToProps`, also
  through a factory: a property of the returned object that is new on every call is reported,
  because `connect` compares the properties one by one. A `connect` with a `mergeProps` argument,
  its own `areStatePropsEqual` or `pure: false` is not reported.
- **A stable `subscribe` and a cached snapshot for `useSyncExternalStore`**
  (`nitpicker/react-no-unstable-store-subscribe`). A `subscribe` argument written inline, or bound
  to a function declared in the same component or hook body outside `useCallback`, is a new
  function on every render, so React unsubscribes and subscribes again each time: declare it at
  module level or wrap it in `useCallback`. A function that takes no parameter (the no-op
  `() => () => {}` used to detect hydration), one made once by an enclosing factory function and
  a project with the React Compiler are not reported for this. A `getSnapshot` or
  `getServerSnapshot` argument (inline, or a function of the same file) that returns an object or
  array literal, `new Map`, `Set`, `Date`, `Array`, `Object`, `URL` or `URLSearchParams`,
  `Object.keys`/`values`/`entries`/
  `fromEntries(...)` or the result of `.filter`, `.map`, `.flatMap`, `.toSorted` or `.toReversed` is
  never the same value twice, so React renders in a loop: return a value the store keeps. The hook
  from `react`, `use-sync-external-store` and `use-sync-external-store/shim` counts.
- **Effects close what they open** (`nitpicker/react-no-leaked-effect-resource`). The
  `react-web-api/no-leaked-*` rules cover listeners, timers, `ResizeObserver` and
  `IntersectionObserver`; this rule covers the rest. Reported in the effect's own statements:
  `new WebSocket`, `EventSource`, `BroadcastChannel`, `Worker`, `SharedWorker`, `MutationObserver`,
  `PerformanceObserver` or `ReportingObserver` (also through `window.`) whose handle is dropped or
  kept in a local variable that is only read through named members, none of them `close`,
  `terminate` or `disconnect`;
  `navigator.geolocation.watchPosition(...)` whose id is dropped or never used; and a
  `requestAnimationFrame` loop whose callback always schedules itself again while the effect never
  mentions `cancelAnimationFrame`. A handle stored in a ref, passed to a function, returned or
  closed anywhere in the effect, a resource opened in a nested function, a loop that stops on a
  condition, and an effect with `[]` in a file that mounts the app (it calls `createRoot`,
  `hydrateRoot`, `ReactDOM.render` or `registerComponent`) are not reported.
- **Effects release the subscriptions they start** (`nitpicker/react-no-dropped-effect-handle`,
  needs type information). In a `useEffect` or `useLayoutEffect` callback that returns no cleanup,
  a call named `subscribe*`, `listen*`, `watch*`, `observe*`, `autorun*`, `addListener*`,
  `addEventListener` or `on` followed by a capital letter or `_` (`onChange`, not `once`), whose result is
  a `() => void` function or has `unsubscribe()` or `dispose()`, and whose result is dropped or kept
  in a local the effect never reads, is reported: the listener stays registered after the component
  unmounts, and every run of the effect (twice on mount under `StrictMode`) adds another. Return the
  handle as the cleanup (`useEffect(() => store.subscribe(onChange), [store, onChange])`) or call it
  in the cleanup. Not reported: an effect that returns any cleanup (it may release the listener
  another way, such as `unsubscribe(handler)`), a handle stored in a ref or passed to a function,
  `once*` and `register*` calls, a receiver created in the same effect, and RxJS `subscribe` after
  `take`, `first` or `takeUntil`. The class form is `nitpicker/no-dropped-subscription-handle`.
- **No array index as `key`** (`react-x/no-array-index-key`): use a stable id from the item. Every
  element rendered from a list has a `key` (`react-x/no-missing-key`) and siblings do not repeat
  one (`react-x/no-duplicate-key`). An element inside an array used as a record is not a list
  item: a two-item pair of a label (a literal, call, member or name) and an element that sits in a
  list of records, is pushed onto a list, or is returned per item by `map` outside the children
  (`entries={[['Revision', <span />]]}`, `entries={errors.map((entry) => [entry.time, <Details />])}`),
  or an array typed as a tuple (a variable or
  `as` type, a list of tuples it sits in, or a tuple list it is pushed onto) needs no `key`. A `key` built from `Math.random()`, `Date.now()`,
  `new Date()`, `performance.now()`, `crypto.randomUUID()` (also through `window.` or
  `globalThis.`), a generator imported from `uuid`, `nanoid`, `cuid`, `@paralleldrive/cuid2`,
  `ulid` or `short-uuid` under any local name, or `randomUUID` from `node:crypto`, directly, inside
  a template or expression, through a `const` declared in the component
  (`const id = crypto.randomUUID(); key={id}`), or through a helper that returns one (a function in
  the same file, `function makeKey() { return Math.random(); }`, or an exported function of a
  project module the file imports, `genId()` from `../shared/ids`; one level deep), is flagged
  (`nitpicker/react-no-random-key`): it changes on every render and remounts the row.
  `react-x/purity` leaves a call inside a `key` to this rule, and the `Math.random` restriction of
  `no-restricted-properties` is dropped where this rule reports the same call, so it is reported
  once.
- **Pure render, no mutation.** State, props and hook results are not mutated
  (`react-x/immutability`: `setList([...list, item])`, `items.toSorted()`). That includes `sort`,
  `reverse` and `splice` called on a prop or a state value in the component body, in JSX or inside
  `useMemo` (`players.sort(byScore)`, `items={items.reverse()}`): they change the array in place, so
  the parent's list is reordered and `reverse` flips back on the second StrictMode render; write
  `players.toSorted(byScore)` or `[...players].sort(byScore)`. Render does not call
  `Date.now()`, `Math.random()` or storage, read or write refs, or set state
  (`react-x/purity`, `react-x/refs`, `react-x/set-state-in-render`). A lazy `useState(() => ...)`
  initialiser is the place for a one-time read; a ref may be lazily initialised in render
  (`if (ref.current === null) ref.current = new Player()`), but its value is read in handlers and
  effects. These rules come from the React Compiler's
  analysis and can flag legitimate code, so each message names the exception. A ref written during
  render is unsafe only when a render can be started and thrown away, which is concurrent
  rendering from React 18, so on an older React `react-x/refs` findings are descriptive: on React
  17 the "latest callback" pattern (`latest.current = onRowClick`) behaves correctly, and the
  message ends with "Applies when you upgrade react to 18 or later." so an upgrade does not start
  with surprises. `nitpicker explain <rule>` names the React version a rule applies from.
- **Components are declared at module level** (`react-x/no-nested-component-definitions`,
  `react-x/static-components`, `react-x/no-nested-lazy-component-declarations`): a component
  declared inside another remounts, and loses its state, on every render. A nested function or
  class is reported by the first rule; `static-components` reports only a component built by a
  call during render (`const Themed = withTheme(Panel)`), so each case gets one message.
- **One form per construct.** `{count && <p />}` renders `0` for a number, so compare
  (`count > 0 && ...`) or use a ternary (`react-x/no-leaked-conditional-rendering`, needs type
  information). In a project that depends on `react-dom` and not on `react-native` or `expo`, an
  operand whose checked type is only strings, booleans and nullish values is left alone on every
  React version, since an empty string renders nothing in the DOM; numbers, `bigint`, `unknown` and
  unions that hold them are still reported. In a React Native app a string operand is reported on
  every React version, since a bare string outside `<Text>` throws. A context value, and a default prop, that is an object, array or function literal
  is a new value on every render: hoist it or wrap it in `useMemo`
  (`react-x/no-unstable-context-value`, `react-x/no-unstable-default-props`). `ref` is a plain prop
  and `<Context value={...}>` is the provider (`react-x/no-forward-ref`,
  `react-x/no-context-provider`); on a head checkout older than 19 their findings are descriptive
  and say they apply when you upgrade react to 19 or later. The React version is the installed
  `react`, else the version locked in `package-lock.json`, `npm-shrinkwrap.json`, `pnpm-lock.yaml`
  or `yarn.lock` (when it fits the declared range), else the declared range; each run prints it
  with its source, such as `Detected react 17.0.2 (installed)`. The major is read once into the
  head policy (`react.major`) and passed to the React plugins as their React version, so base and
  head are measured on the same version.
- **Browser APIs** (`eslint-plugin-react-dom`): no `dangerouslySetInnerHTML` (render JSX; sanitised
  and reviewed HTML needs an exception for `react-dom/no-dangerously-set-innerhtml`), an explicit
  `type` on every `<button>`, `rel="noreferrer noopener"` next to `target="_blank"`, no
  `javascript:` URLs. Effects clean up after themselves (`eslint-plugin-react-web-api`): an
  `addEventListener` is paired with `removeEventListener` of the same named function, and a
  `setInterval`, `setTimeout`, `ResizeObserver` or `IntersectionObserver` is cleared or
  disconnected in the returned cleanup. Fetching in an effect is covered by the data-fetching rule
  above.
- **No direct DOM changes in components** (`nitpicker/react-no-direct-dom`), in files that render
  JSX, files under `ui/`, `shared/` and `lib/` (the helpers UI code imports) and hook files
  (`use*`). `document.getElementById`/`querySelector`/`querySelectorAll` and `getElementsBy*`
  (also through `window.document`, `globalThis.document`, an alias of `window` or `document` in a
  `const` or a `let` that is never reassigned, or an element's `ownerDocument`), assignments to
  `.innerHTML`, `.outerHTML`, `.innerText` or `.textContent`, `insertAdjacentHTML`,
  `insertAdjacentText`, `setHTMLUnsafe`, `createContextualFragment` and `document.write`/`writeln`,
  and `.className`, `.style.*`,
  `style.setProperty`/`removeProperty`, `Object.assign(el.style, ...)` or `classList.add`,
  `remove`, `toggle`, `replace` on anything but a ref (`ref.current`, or a const read from it),
  `document.documentElement` or `document.body` are flagged: state and props drive the DOM.
  `setAttribute`, `removeAttribute` and `toggleAttribute`, and inserting nodes (`append`,
  `appendChild`, `prepend`, `insertBefore`, `replaceChildren`, ...) are flagged on a queried or
  created element and on `document.head`; `documentElement` and `body` may change their attributes,
  and a ref may receive children. Render into another node with `createPortal`. Files under
  `adapters/` are checked even without JSX. The file that mounts the app with `createRoot`,
  `hydrateRoot` or `createPortal` may look up its container. Glue for a third-party widget or a
  file download needs an exception.
- **Form fields** (`nitpicker/react-field-has-label`, `nitpicker/react-controlled-input`). An
  `<input>`, `<textarea>` or `<select>` has a label: wrapped in `<label>` or in a label component
  (any component named `Label` or ending in `Label`: `<FormLabel>`, `<Form.Label>`), an `id` that a
  `<label htmlFor>` or a label component with `htmlFor` (`<Label htmlFor="email">`, `<Form.Label>`)
  in the same file points to (a computed `id` is accepted), `aria-label` or
  `aria-labelledby` (hidden, submit, reset, button and image inputs, and fields with spread props,
  are left alone). A field is either controlled (`value` or `checked` with `onChange`, `readOnly`
  or `disabled`) or uncontrolled (`defaultValue`), never `value` with `defaultValue`; a form library
  that needs otherwise takes an exception.
- **One styling approach** (`nitpicker/react-single-styling-approach`), chosen with
  `react.styling`: `class-names` (`className` with CSS Modules, plain stylesheets or utility
  classes; inline `style` objects and CSS-in-JS libraries are flagged), `css-in-js` (styled-components,
  Emotion, Stitches, goober, Linaria; stylesheet imports and inline `style` objects are flagged) or
  `inline-style` (`style` objects; stylesheet imports and CSS-in-JS libraries are flagged) or
  `style-sheet` (React Native `StyleSheet.create` styles; inline `style` objects of fixed values,
  stylesheet imports and CSS-in-JS libraries are flagged). Unset, the approach is the one most
  source files of the head checkout use: files that import a stylesheet or pass `className`, files
  that import a CSS-in-JS library, files that call `StyleSheet.create` and files with inline
  `style` objects are counted, and the largest group wins (ties in that order). Only with no
  styling in the code yet does `package.json` decide: `css-in-js` when it lists one of those
  libraries, `style-sheet` when it lists `react-native` or `expo`, else `class-names`. The approach
  is resolved once into the head policy (`react.styling`) and both sides are linted with it, so a
  pull request that adds MUI and Emotion does not turn every CSS Modules file into a finding.
  A `style` object is flagged only when all its values are fixed (literals, or arrays and objects
  of literals): a value computed at runtime (`style={{ width: progress }}`,
  `<Animated.View style={{ opacity: fade }} />`, `{ paddingTop: insets.top }`) is the allowed use
  of `style` under every approach, and the message names the form for fixed values (a class with
  `className={styles.title}`, a styled component, or a module-level `StyleSheet.create`). The
  object is checked when it is written inline, bound to a `const` in the same file (also
  `style={styles.box}` and `styles['box']` on a `const styles = { box: {...} }`), or reached
  through `?:`, `&&`, `??`, `satisfies` or `as`; `css=` and `sx=` props, `style` inside spread
  props and a `style` value that is not an object literal (`style={style}`) are not checked. An
  object of only CSS custom properties (`'--progress': percent`) is allowed. This is the default
  because inline `style` objects of fixed values are the usual agent slop.
- **No hard-coded colors** (`nitpicker/react-no-hardcoded-colors`). Every production source file
  of the scope is checked (`.ts` and `.mjs` helpers included; tests and story files,
  `*.stories.*` and `*.story.*`, are not; the story pattern is `storyGlobs` in
  `eslint-config/scope-support.mjs`, shared with the i18n scope). A whole string that is a 6- or
  8-digit hex color (`'#336699'`) or a color function with
  literal arguments (`rgb()`, `rgba()`, `hsl()`, `hsla()`, `hwb()`, `lab()`, `lch()`, `oklab()`,
  `oklch()`, `color(display-p3 ...)`) is reported anywhere. A 3- or 4-digit hex (`'#add'`) and a
  named color (`red`, `gray`) are reported only in a color position, so ids, hashes and anchors
  that happen to look like colors are left alone. The color positions are:
  - the value of `color`, `backgroundColor`, `background`, `borderColor`, `fill`, `stroke`,
    `outlineColor`, `textDecorationColor` or `caretColor`, as an object key or as a JSX attribute
    (`<svg fill="red">`). A named color under such a key is reported only in a JSX attribute or in
    a style context, so domain data such as `{ name: 'Tee', color: 'black' }` passes;
  - a style context: the JSX `style`, `sx` and `css` attributes, an object passed to `styled`,
    `css`, `keyframes`, `createGlobalStyle` or `StyleSheet.create`, and an object typed or
    asserted as `CSSProperties` and similar style types. Compound values are checked there
    (`border: '1px solid #ccc'`, `boxShadow: '0 0 4px rgba(0, 0, 0, 0.2)'`);
  - the text of a `styled.x`, `styled(X)`, `css`, `keyframes` or `createGlobalStyle` template
    (comments and `url(#id)` references are ignored), where a named color is reported as the
    whole value of a color property (`color: red;`, `background-color: white !important;`);
  - a CSS declaration in any other string or template, with a color-bearing property name at the
    start or after `;` or `{` (`'border: 1px solid #ccc'`, `'a:1; --brand: #336699'`), so prose
    such as `'Invalid color: #fff is not allowed'` passes, and a Tailwind arbitrary value
    (`bg-[#336699]`, `bg-[rgb(0,0,0)]`).

  Prose that mentions a color function (`'Use rgb(255, 0, 0) format'`), `rgb(var(--brand-rgb))`,
  `transparent`, `currentColor`, `inherit`, `initial` and `unset` are fine. Take the color from the
  theme or palette (a theme token, a CSS variable, `currentColor`). The file or folder that
  defines the palette gets one exception for the rule (`src/theme/**`); there is no filename
  heuristic.

- **One optional input per concept** (`nitpicker/no-singular-and-plural-prop`). Component props
  are one of the inputs this rule checks everywhere; see [Everywhere](everywhere.md).
- **Exclusive props are a type, not a check** (`nitpicker/no-runtime-exclusive-props-check`). An
  `if` in a component body whose condition tests two or more of its own props the same way (`a && b`,
  `!a && !b`, `a !== undefined && b !== undefined`, `a != null && b != null`, only `&&` chains of
  props with nothing else in them) and whose branch rejects, by `throw`, `console.error(...)` or
  `console.warn(...)`, is flagged: make the props a discriminated union
  (`{ icon: Icon; image?: never } | { image: string; icon?: never }`) so the compiler rejects the
  combination. Props are the destructured parameter names or `props.name`. A branch that renders a
  fallback, returns `null`, logs at another level or sets state is not flagged, and neither is a check
  inside a nested function or a hook callback.
- **A story for every component, where Storybook is used** (`component-story-missing`, a check of
  the `structure` analyzer, not an ESLint rule). A package whose nearest `package.json` lists
  `storybook` or an `@storybook/*` package is checked: each source file in it that exports a real
  component (a function returning JSX, a `memo` or `forwardRef` result or a class extending
  `Component` or `PureComponent`; not objects, arrays or tables holding JSX) needs a story. The
  story is `<Name>.stories.<ext>` or `<Name>.story.<ext>` (any code extension, the story pattern
  the i18n scope uses), anywhere under the source roots of the same package (beside the component,
  in a `__stories__` folder or in a top-level `src/stories/` as Storybook's setup creates it), named
  after any component the file exports, after the file, or after the folder for an `index.*` file
  (`Card/index.tsx` with `Card/Card.stories.tsx`). MDX docs pages do not count, because they hold
  no stories. Story files and files under `__stories__` or `stories` are not components. Each
  component of a file without a story is its own finding, located at its declaration, so a second
  component added to a file that has none is a new finding. A finding is enforced when more than half of the checked
  components have a story, and only reported (`descriptive`) otherwise, so a project adopting
  stories is not failed on every old component. That decision, and whether Storybook is present, are
  read from the head checkout on both sides of a comparison, so a pull request that adds Storybook or
  crosses the half mark does not turn untouched components into new findings. An exception lists the
  file; the message carries the exact entry:
  `{"rule":"component-story-missing","paths":["src/Card.tsx"],"reason":"..."}`.
- **TypeScript sources in a TypeScript project** (`javascript-in-typescript-project`, a check of
  the `structure` analyzer). In a project with a `tsconfig.json` (read from the head checkout on
  both sides), every `.js`, `.mjs`, `.cjs` or `.jsx` file under the source and test roots is a
  finding with the file as its identity, so only a file a change adds fails. The message names the
  TypeScript file to write instead (`.mjs` to `.mts`, `.jsx` to `.tsx`) and the exception entry,
  `{"rule":"javascript-in-typescript-project","paths":["src/cli.mjs"],"reason":"..."}`.
  `layout.entryPoints` are skipped, and the JavaScript preset does not run the check.
- **Accessibility** (`jsx-a11y/*`): the recommended `eslint-plugin-jsx-a11y` rule set plus
  `control-has-associated-label` (buttons, links and roles need text or `aria-label`; form fields
  are covered by the field rule above), `anchor-ambiguous-text` (no "click here"),
  `no-aria-hidden-on-focusable` and `prefer-tag-over-role`, as errors. `<label>Name <TextField /></label>`
  counts as a labelled control for any capitalised component.
  `jsx-a11y/mouse-events-have-key-events` is configured beyond the recommended default, which only
  checks `onMouseOver`/`onMouseOut`: `onMouseEnter` also needs `onFocus` and `onMouseLeave` also
  needs `onBlur`, so hover-only cards are caught. Each jsx-a11y message ends with the allowed form
  where one exists (`accessibilityHints` in `eslint-config/react/rules/accessibility/accessibility-rules.mjs`,
  for example "Give it visible text (`<button>Close</button>`) or `aria-label="Close"`; `title` is
  not a label.") and with the exception route.
- **`null` for refs and contexts.** `null` stays banned, except as the argument and the type
  argument of `useRef` and `createContext` (`useRef<HTMLDivElement>(null)`,
  `createContext<Theme | null>(null)`), where React's types need it.
- `@typescript-eslint/no-misused-promises` stops flagging `async` event handlers in JSX attributes
  (`onClick={async () => ...}`), which is the normal React form. `no-confusing-void-expression`
  stops flagging a shorthand arrow whose contextual type returns `void`
  (`onChange={(event) => setTitle(event.target.value)}`).
- **Component tests** (test files only: the test roots, which default to `test`, `tests`,
  `__tests__` and `e2e` at the repo root, `*.test.*` and `*.spec.*` files under the source roots,
  and `__tests__` directories under them). They need no particular test runner (Vitest or
  Jest), and report in every `.tsx` and `.jsx` test (except Playwright and Cypress component
  tests), in a test that imports `@testing-library/*`, `react`, `react-dom` or another `react-*`
  package, `enzyme`, `react-test-renderer`, or a project `test-utils` module (relative, through a
  tsconfig `paths` alias such as `@/test-utils`, or re-exported by a barrel), in a test that mocks
  `react` or `react-dom` with `vi.mock`/`jest.mock`, and in a test that imports a project helper
  that imports `@testing-library/*`, `enzyme` or `react-test-renderer` (`@/test/render` exporting
  its own `renderApp`, also through a barrel such as `@support`; followed up to four imports deep),
  so Playwright and domain tests in the same roots are left alone. An import of such a helper counts
  as the Testing Library import, so queries on what it returns are checked. Query by accessible
  role, not test ids (`testing-library/no-test-id-queries`) or DOM traversal, class selectors and
  `container` queries (`testing-library/no-node-access`): `screen.getByRole('button', { name: 'Save' })`,
  or `toHaveFocus()` for focus. Query through `screen`, not through queries destructured from
  `render(...)` (`testing-library/prefer-screen-queries`, in Testing Library's own React
  recommendations); `within(element)` scopes a query to part of the page. Drive the component with `userEvent`, not `fireEvent`
  (`testing-library/prefer-user-event`), and `await` every `userEvent` call, `findBy*` query and
  `waitFor` (`testing-library/await-async-events`, `await-async-queries`, `await-async-utils`);
  a project on user-event v13, whose calls are synchronous, needs an exception for
  `await-async-events`. Create the user with `const user = userEvent.setup()`
  (`testing-library/prefer-user-event-setup`, for the default and the named `userEvent`
  import alike). Check presence with `getBy*` and absence with
  `queryBy*` (`testing-library/prefer-presence-queries`). Keep side effects such as `fireEvent`,
  `userEvent` calls and `render` out of a `waitFor` callback, which may run them many times
  (`testing-library/no-wait-for-side-effects`); do not wait for a snapshot, which is then
  compared at an unknown moment (`testing-library/no-wait-for-snapshot`); and do not pass a regular expression with the
  `g` flag to a query, since its `lastIndex` makes every other query miss
  (`testing-library/no-global-regexp-flag-in-query`). Do not wrap `render` or `user` calls
  in `act` (`testing-library/no-unnecessary-act`), leave `screen.debug()` and other debug
  output in (`testing-library/no-debugging-utils`) or call `cleanup` yourself
  (`testing-library/no-manual-cleanup`, on where Testing Library cleans up by itself: under Jest
  and Mocha, whose `afterEach` is global, and under Vitest when its config sets `globals: true`;
  under `node:test`, which has no global `afterEach`, and under Vitest without `globals`, Testing
  Library cannot register its own cleanup, so the `afterEach(cleanup)` a setup file needs passes). Do not test implementation details
  (`nitpicker/react-test-no-implementation-details`): no `.instance()`, no `.state()` or `.setState()` on
  an enzyme or test-renderer wrapper (a store's `setState` is fine), no test-renderer
  `findByType`/`findByProps`, no React fiber internals (`_reactInternals`,
  `stateNode`, `memoizedState`) and no `spyOn` on a React hook (`vi.spyOn(React, 'useState')`,
  `jest.spyOn(R, 'useEffect')`, `vi.spyOn(require('react'), 'useState')`, with `React` or any
  binding of `react`: a default, namespace, `{ default as R }`, `import = require`, `require`
  (anywhere in the file), `await import('react')` or `vi.importActual('react')` binding, or an
  alias such as `const R = React`), and no `vi.mock('react', ...)` or `jest.mock('react', ...)`
  (nor a `react-dom` mock that replaces a hook); Testing Library's guiding principle is to
  test the way the software is used, so assert what the user sees, or test a custom hook with
  `renderHook`. An element with no role or accessible name needs an exception. A test file that hovers
  (`user.hover`, `userEvent.hover`, `fireEvent.mouseEnter` or `mouseOver`, or a `user.pointer` call
  that only moves to a `target`) must also exercise the keyboard path somewhere in the same file:
  `user.tab()`, `user.keyboard(...)`, `user.type(...)` with a `{Enter}`-style key token, `.focus()`,
  `fireEvent.focus`, `focusIn`, `keyDown`, `keyUp` or `keyPress`, a `press`, `down` or `up` call
  (`locator.press('Enter')`), or any call through a `keyboard` object (`page.keyboard.press('Tab')`).
  `nitpicker/hover-test-needs-keyboard`
  reports the first hover when none appears: add a test that tabs to the element and asserts the
  same state. A hover-only control gets an exception. A project with
  `@testing-library/react-native` keeps `testID` queries, the idiom there.
- **Component test setup.** A Vitest project needs four things before the first component
  test passes: `test.environment: 'jsdom'` (or `happy-dom`) in the Vitest config;
  either `test.globals: true`, so Testing Library registers its `cleanup` after each test, or
  `afterEach(cleanup)` in a setup file (without one of them the second test that renders sees the
  first one's DOM; `testing-library/no-manual-cleanup` follows the project's choice, read into the
  head policy as `react.autoCleanup`);
  `import '@testing-library/jest-dom/vitest'` in a file listed in `test.setupFiles`, for
  `toBeInTheDocument()` and the other DOM matchers; and the named import
  `import { userEvent } from '@testing-library/user-event'`, because the default import has no
  `setup()` under `module: NodeNext`. When a test fails with `document is not defined`,
  `Invalid Chai property: toBeInTheDocument` or `afterEach is not defined`, the `tests-failed`
  message ends with a hint that names the missing setup line
  (`adapters/quality-areas/reporting/failure-lines.mjs`).
- **Snapshot-only tests are allowed.** No rule bans a test whose only assertion is
  `toMatchSnapshot()` or `toMatchInlineSnapshot()`. A snapshot can pin a rendered structure
  deliberately, and there is no general recommendation against it nor a weird pattern with a
  standard alternative. The bans above still apply inside such a test.
- **Use the library's component** (`redefined-library-component`, reported by the `structure`
  check). A component definition (a top-level PascalCase function, or `const` arrow function,
  function expression, `memo` or `forwardRef`, in a `.tsx` or `.jsx` file) whose name is one that
  production files render from a package is reported, for example a second `Card` when `<Card />`
  from `@acme/ui` is rendered in several files. A name counts only when the package is listed in the
  `package.json` of the file (or the project root), so a bundler alias such as `@components/Button`
  is not a package, and only when the project uses it as a JSX element, so a `Request` or an ORM
  `Table` that is never rendered does not. Names come from named imports rendered as a top-level
  element (the imported name, not the local alias) and a default import of a deep path whose last
  segment is the local name (`import Button from '@mui/material/Button'`); a namespace member
  (`<Tabs.List />`) and the icon packages of `scopePackages.icons` (an imported `Search` icon) do
  not count. Relative imports, `tsconfig.json` aliases such as `@/` and `~/`, and type-only imports
  are not packages. A file that imports anything from a package that exports the name, directly or
  through project modules that re-export it (a `../ui` barrel over `@acme/ui`), is not reported: it
  is a wrapper. A workspace package counts as a library, but its own components are not reported
  against it. Use the library's component, compose it under a different name, or rename the new one.
- **Use the icon library** (`new-icon-asset`, reported by the `structure` check). An icon-sized
  `.svg` file (a `viewBox`, or without one a `width` and `height`, of 48 or less in both dimensions;
  logos and illustrations are larger, and a sprite sheet with neither is not an icon) under the
  source roots is reported when `package.json` lists an icon package, one of the names in
  `scopePackages.icons` in `languages/typescript/preset/eslint-config/scope-support.mts`
  (`lucide-react`, `react-icons`, `@heroicons/react`, `@mui/icons-material`, `@tabler/icons-react`,
  `@phosphor-icons/react`, ...). The framework favicon conventions (`icon.svg`, `favicon.svg`,
  `apple-icon.svg`), names with `logo` or `brand` in them, and generated, test, excluded,
  `__mocks__/`, `__fixtures__/`, `fixtures/` and `stories/` folders are skipped, and the extension
  matches in any case. Both the React scope and the icon package are read once from the head
  checkout and written into the head policy for both sides, like `react.enabled`, so a pull request
  that adopts an icon package does not report every old svg. Existing files are baselined by path. A
  new icon or illustration that is a design decision needs an exception for the file.

## Known upstream bugs

- Rules that work out a constant's value (`react-x`, `react-dom`, `react-web-api` and `regexp` rules)
  read the names in its initializer where the initializer stands. The plugins look those names up
  from the place that uses the constant, so with `const x = 1; const a = x;` they take `a` for 2
  inside a block that declares its own `const x = 2`. The preset does not copy this.

## Known differences from the original rules

The maintainers decided in #3900 that a rule is hardened against false positives even where it then
reports less than the plugin it comes from. These are the places where the preset reports less than
the original rule, each with a fixture for the left-out shape and one for the case that is still
reported (`engine/tests/fixtures/`, and the rows the plugin reports that the engine leaves out in
`engine/tests/expected/*-differences.json`):

- `jsx-a11y/control-has-associated-label` ignores `<td>`: a table cell is not a control. A spacer
  cell, or one whose text sits deeper than the rule looks, was reported as an unlabelled control.
  `<th>` and `<button type="button"><svg /></button>` are still reported.
- `jsx-a11y/click-events-have-key-events` and `jsx-a11y/no-static-element-interactions` leave an
  element alone when each of its handlers only stops the event or moves focus through a ref:
  `<div onClick={(event) => event.stopPropagation()}>` around a menu, or
  `<div onClick={() => inputRef.current?.focus()}>` around the input a keyboard user reaches
  directly. The handler may be inline, a local function or a `const` set to one (or to a
  `useCallback` of one). A handler that does anything else, `<div onClick={() => save()}>`, is still
  reported.
- `jsx-a11y/prefer-tag-over-role` reports only an element of the DOM with a literal `role`. A
  component (`<Flex role="list">`, `<Menu.Title role="heading">`) passes the role to the element it
  renders, so the advice to use another tag cannot be followed where it is called, and a computed
  `role={kind}` is decided at run time. `<div role="list">` is still reported.
- `jsx-a11y/label-has-associated-control` takes the message components of react-intl and
  react-i18next (`FormattedMessage`, `FormattedHTMLMessage`, `Trans`) for text, so
  `<label htmlFor="q"><FormattedMessage defaultMessage="Keywords:" /></label>` has accessible
  text. The preset's `[A-Z]*` control pattern made them count as controls. An empty label and one
  that holds only another component (`<label htmlFor="b"><Icon /></label>`) are still reported.
- `react-x/immutability` leaves `clear()`, `start()`, `stop()`, `cancel()`, `abort()`, `reset()`
  and `dispose()` alone on what a custom hook returns (`const timer = useTimeout(); timer.clear()`):
  those act on an imperative handle, not on a value rendering reads. The same calls on a value from
  one of React's own hooks (`useState`, `useMemo`, `useContext`, ...), and any mutation of props or
  state, are still reported.
- `react-x/refs` does not report "Passing a ref to a function" for a name that only looks like a
  ref: an import, or a value a call that is neither `useRef`/`createRef` nor a hook makes
  (`const errorApiRef = createApiRef({ id })`, then `apis.get(errorApiRef)`). It also leaves a ref
  passed to a function of the file that returns a function (`wrapWithRef(nodeRef, handler)`), which
  reads the ref only when that function runs. `measure(nodeRef)` that reads `ref.current` right away
  is still reported.
- `react-x/static-components` leaves a component that a hook returns alone
  (`const [Root, rootProps] = useSlot('root', Anchor)`), and one a `useMemo` picks from existing
  components (`useMemo(() => (external ? Anchor : Bold), [external])`): neither is a new type on
  each render. A `useCallback`, whose callback is the component, a `useMemo` that builds one
  (`useMemo(() => withTheme(Anchor), [])`) and `withTheme(Bold)` in the render body are still
  reported.
- `react-x/no-array-index-key` leaves the index alone as the key of a list with no data:
  `[...Array(5)]`, `Array(n)` or `new Array(n)` (filled or not), `Array.from({ length: n })`, or a
  `const` set to one. A loading skeleton or a row of spacers has no other key, and its order never
  changes. `items.map((item, index) => <Row key={index} />)` is still reported.
- `react-hooks/rules-of-hooks` leaves four shapes alone. In a `*.stories.*` file, a hook called
  straight in a story's `render` function or a named function in its `decorators`: Storybook renders
  both as components. A hook whose only condition is a build-time `process.env.NODE_ENV` comparison
  with a string (`if (process.env.NODE_ENV !== 'production') useDebugValue(value)`), with no early
  return before it: one bundle always takes the same branch. A hook in a static `use()` (or
  `useX()`) method of a class, which is itself a hook. A call of `use` that is a parameter of the
  enclosing function, as in a Playwright fixture (`async ({ page }, use) => { await use(page); }`).
  A conditional hook inside a story's `render`, a hook in another function of a story file, a hook
  behind any other condition and a hook in an instance method are still reported. Files that import
  `@playwright/test` also get `no-empty-pattern` with `allowObjectPatternsAsParameters`, so the
  `async ({}, use)` fixture form passes there as it does under `e2e/`.

The preset's own React rules have no original to differ from; these exceptions were added the same
way, after the same audit:

- `react-no-direct-dom` leaves an element alone that the code is handed rather than takes from the
  page: a parameter (a ref callback's `node`, a transition callback's `node`, floating-ui's
  `apply({ elements })`) or a prop, and what is read from it (`elements.floating.style`). An element
  from `document` (`document.querySelector('#toast').classList.add('open')`) is still reported, and
  so is `innerHTML` on any element.
- `react-no-effect-derived-state` leaves a setter alone that is fed a DOM measurement
  (`setWidth(ref.current.getBoundingClientRect().width)`, `offsetHeight`, `getComputedStyle`), or
  that runs after the effect started a request, timer or subscription (`startRequest(id);
setReady(true)`, `setTimeout`, `fetch`, `subscribe`, `dispatch`, ...). A setter that mirrors a prop
  (`setCopy(value)`), resets state on a prop change, or copies storage with nothing else in the
  effect is still reported.
- `react-no-effect-event-handling` leaves a prop callback alone when there is no event handler to
  move it into: a registration with a parent (`registerSaveAction(handler)`, names starting with
  `register`, `subscribe` or `attach`), a DOM measurement handed on (`onSize(ref.current.offsetHeight)`),
  or data that arrived from outside, read in the call's arguments or in the condition that guards it
  (a value from a custom hook such as `useQuery`, or state that a promise callback or an `async`
  function sets). `if (submitted) onSave(form)`, where a click sets `submitted`, is still reported.
- `react-no-hardcoded-colors` leaves the paint of an SVG drawing alone: `fill`, `stroke`,
  `stopColor`, `floodColor` and `lightingColor` on a lowercase element inside `<svg>` (an
  illustration, a logo, a gradient stop), and `content` on `<meta>`, which needs a literal. A color
  on `<svg>` itself, on a component, or in `style`, `sx` and `color` props is still reported.

## Vite, Next.js and other framework conventions

- **App entry.** The file that mounts the app runs work at import time on purpose. When
  `package.json` lists `vite` (or a `vite.config.*` exists), the module scripts of `index.html`
  (`<script type="module" src="/src/main.tsx">`), else the first of `src/main.tsx`, `src/main.ts`,
  `src/main.jsx` and `src/main.js` that exists, are detected as entry points and the module-load
  rule skips them. List another entry file yourself:
  `"layout": { "entryPoints": ["src/main/main.tsx"] }`. Side-effect imports of stylesheets
  (`import './index.css'`, also `.scss`, `.sass`, `.less`, `.styl`, `.pcss`) are not module-load
  effects.
- **CSS Modules and assets.** `import styles from './panel.module.css'` and image imports need
  types. Add `vite/client` to `types` in `tsconfig.json`, or put
  `/// <reference types="vite/client" />` in a `.d.ts` under `src/` (what `create-vite` generates as
  `vite-env.d.ts`), or declare the module in a `.d.ts`. Hand-written `.d.ts` files under the source
  roots are part of the type-check program, so these declarations take effect.
- **Default exports.** The framework files that need `export default` are detected from the head
  checkout and allowed: with `next` in `package.json` (or a `next.config.*`), the App Router files
  `page`, `layout`, `loading`, `error`, `global-error`, `not-found`, `template`, `default` and
  `route`, `forbidden` and `unauthorized` and the metadata routes `sitemap`, `robots`, `manifest`,
  `icon`, `apple-icon`, `opengraph-image` and `twitter-image` under `app/` or `src/app/`, every
  file under `pages/` or `src/pages/`, and `middleware` or `proxy` (Next 16) at the root or in
  `src/`; with `@react-router/dev`, an `@remix-run/*` package or a `react-router.config.*` file,
  the route modules: `app/root.*`, `app/routes.*`, `app/entry.client.*`, `app/entry.server.*` and
  every file under `app/routes/`; with `@storybook/*` or `storybook` (or a `.storybook/` folder),
  `*.stories.*` and `*.story.*`; with `expo-router`, every file under `app/` or `src/app/`. The
  detected globs and entry points are written into the head policy (`frameworks`) for both sides.
  Other framework files take an exception scoped to those paths:
  `"exceptions": [{ "rule": "nitpicker/no-default-export", "paths": ["src/routes/**"], "reason": "framework file convention" }]`.
  The default-export ban is its own rule, so the exception lifts nothing else for those paths.
- **Lazy components.** The standard `lazy(() => import('./x').then(...))` is a promise chain. Use
  `lazy(async () => ({ default: (await import('./badge.js')).Badge }))`.
- **`null`.** `useRef<HTMLDivElement>(null)` and `createContext<T | null>(null)` are allowed. Anything
  else a library forces is an exception for `nitpicker/no-null` on those paths (promise chains a
  library forces: `nitpicker/no-promise-chain`).

`eslint-plugin-regexp` (MIT) supplies the `regexp/` rules (super-linear backtracking, the `g` and
`y` flags, and dead or redundant pattern parts) in every project, React or not. Where a rule's message
or fix would hold half of a character such as an emoji, the message shows that half as an escape
(`\ude00`), and the fix rewrites the whole character or is left out.

The plugins are `eslint-plugin-react-hooks`, `eslint-plugin-react-x`, `eslint-plugin-react-dom` and
`eslint-plugin-react-web-api` (the last three are eslint-react, MIT, pinned to one version),
`eslint-plugin-jsx-a11y-x` and `eslint-plugin-testing-library` (whose peer range includes ESLint 10). `eslint-plugin-react` and `eslint-plugin-jsx-a11y` declare no ESLint 10
support, so their maintained, ESLint 10 compatible counterparts are used.
