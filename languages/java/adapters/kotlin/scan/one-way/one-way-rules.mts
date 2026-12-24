export const POTENTIAL_BUGS = 'potential-bugs';
export const COROUTINES = 'coroutines';
export const STYLE = 'style';

export const ONE_WAY_RULES = [
  {
    name: 'UnsafeCallOnNullableType',
    ruleset: POTENTIAL_BUGS,
    allowed:
      'Handle null with `value ?: return`, `value?.let { ... }`, or `checkNotNull(value) { "why" }` when null is a bug.',
  },
  { name: 'CastNullableToNonNullableType', ruleset: POTENTIAL_BUGS },
  {
    name: 'CastToNullableType',
    ruleset: POTENTIAL_BUGS,
    allowed: 'Use `as? T` and handle the null; `as T?` still throws when the type is wrong.',
  },
  {
    name: 'DontDowncastCollectionTypes',
    ruleset: POTENTIAL_BUGS,
    allowed:
      'Copy it with `toMutableList()`, `toMutableMap()` or `toMutableSet()`, or ask for the mutable type at its source.',
  },
  {
    name: 'TooGenericExceptionCaught',
    ruleset: 'exceptions',
    allowed: 'In a test, use `assertFailsWith`.',
  },
  { name: 'GlobalCoroutineUsage', ruleset: COROUTINES },
  {
    name: 'SuspendFunSwallowedCancellation',
    ruleset: COROUTINES,
    allowed:
      'Make a direct suspend call and catch only the specific exception you expect, so cancellation still reaches the coroutine.',
  },
  {
    name: 'InjectDispatcher',
    ruleset: COROUTINES,
    mainOnly: true,
    allowed:
      'Inject the dispatcher (`dispatcher: CoroutineDispatcher = Dispatchers.IO` as a parameter default), so a test can pass a test dispatcher.',
  },
  {
    name: 'RedundantSuspendModifier',
    ruleset: COROUTINES,
    allowed: 'Remove the `suspend` modifier, or call a suspending function in the body.',
  },
  {
    name: 'SleepInsteadOfDelay',
    ruleset: COROUTINES,
    allowed:
      'Use `delay`, which suspends the coroutine instead of blocking its thread (in a test, `delay` under `runTest` runs in virtual time).',
  },
  {
    name: 'SuspendFunWithFlowReturnType',
    ruleset: COROUTINES,
    allowed:
      'Remove `suspend` and return the Flow from a plain function: a Flow is cold, and collecting it is what suspends.',
  },
  {
    name: 'SuspendFunWithCoroutineScopeReceiver',
    ruleset: COROUTINES,
    allowed:
      'Either keep `suspend` and use `coroutineScope { ... }` inside, or drop `suspend` for an extension that only launches coroutines in the receiver scope.',
  },
  { name: 'ForbiddenMethodCall', ruleset: STYLE },
  {
    name: 'UnnecessaryLet',
    ruleset: STYLE,
    allowed: 'Call the member directly; `let` is for `value?.let { ... }`.',
  },
  {
    name: 'UnnecessaryApply',
    ruleset: STYLE,
    allowed: 'Remove `apply`; use it only to configure an object you just created.',
  },
  { name: 'UseLet', ruleset: STYLE },
  {
    name: 'CollapsibleIfStatements',
    ruleset: STYLE,
    allowed:
      'Merge them into one `if (a && b)`, with a condition that holds `||` in parentheses; nesting stays when the outer `if` has an `else` or other statements.',
  },
  {
    name: 'UnusedParameter',
    ruleset: STYLE,
    mainOnly: true,
    allowed:
      'Remove the parameter and update the callers, or use it. An override, `main`, a function with any annotation other than `@Deprecated`, `@Suppress`, `@Throws`, `@JvmStatic`, `@JvmOverloads` or `@JvmName` (`@GetMapping`, `@Bean`, `@Test`, `@Inject`, ...) and a name starting `ignored` or `unused` are skipped.',
  },
  { name: 'UseDataClass', ruleset: STYLE },
  { name: 'ForbiddenImport', ruleset: STYLE },
  { name: 'ForbiddenComment', ruleset: STYLE },
  {
    name: 'DataClassShouldBeImmutable',
    ruleset: STYLE,
    allowed: 'Make the property a `val` and build a changed copy with `copy(...)`.',
  },
].map((rule) => ({ ...rule, id: `detekt.${rule.ruleset}.${rule.name}` }));
