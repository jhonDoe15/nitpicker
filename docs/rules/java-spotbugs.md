# Java and Kotlin: SpotBugs rules A to L

The SpotBugs bug patterns from A to L that the Java and Kotlin presets run on compiled classes: Java with Gradle or Maven, Kotlin with Gradle. This page lists 234 rules. [All pages](README.md).

The guide for these rules: [docs/java-preset.md](../java-preset.md).

SpotBugs 4.9.8 is under the LGPL-2.1, so this page names each rule and its category only; the description is in the documentation each entry links to.

In the Java preset, an entry of `exceptions` names a finding as it prints, `<tool>/<rule>` with one of the tools `pmd`, `spotbugs`, `errorprone`, `archunit`, `effects`, `google-java-format`, `palantir-java-format`, `jacoco`, `checkstyle`, `crap`, `duplicates`, `pit`, `structure`, `coupling`, `javac`, `forbiddenapis`, `dependencies`, `spring` and `test-runtime`, or one of these rules: `function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`, `function-complexity-limit`, `crap-score-limit`, `crap-coverage-unknown`, `changed-branch-coverage`, `mutant-survived`, `mutant-nocoverage`, `duplicate-clone`, `stability-direction`, `package-cycle`, `no-production-runtime`, `file-lines-limit`, `line-length-limit`, `folder-files-limit`, `slow-test`, `committed-env-file`, `committed-private-key`, `committed-binary`, `large-file`, `committed-build-output`, `committed-minified-bundle`, `migration-order`, `migration-hardcoded-name`, `migration-changed`, `migration-not-null`, `test-asserts-a-mock`, `start-schema-push`, `foreign-key-index`, `field-limit-mismatch`, `musl-default-allocator`, `lint-check-suppressed-everywhere`, `pmd-xpath-rule-mistake`, `only-end-to-end-covered`, `new-member-hits-default`, `co-change`, `duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `near-duplicate`, `decided-condition`, `duplicate-branch`, `result-slip`, `integer-slip`, `shorter-condition`, `shared-used-by-one-feature`, `feature-internal-import`, `shared-imports-feature`, `feature-cycle`, `foreign-feature-persistence`, `test-only-export`, `doc-comment-content`, `test-console-output`, `mutable-state-escape`, `context-threading`, `caller-protocol`, `protocol-contract`, `forwarding-chain`, `disjoint-consumer-groups`, `data-clump`, `repeated-policy-decision`, `foreign-state-decision`, `shallow-module`, `refused-member`, `pass-through-module`, `repeated-format`, `restated-list`, `second-library`, `repeated-condition`, `conflicting-default`, `library-copy`, `repeated-conversion`, `repeated-block`, `unread-setting`, `folder-depth-limit`, `class-methods-limit`, `class-fields-limit` and `inheritance-depth-limit`. The Kotlin preset takes the same `<tool>/<rule>` form for the Java sources of a mixed module.

Unless an entry says otherwise:

- **Presets:** Java and Kotlin
- **Analyzers:** `java` (Java); `kotlin` (Kotlin)
- **Builds:** Gradle and Maven
- **Fix:** None: fix it by hand.

<a id="spotbugs-aa-assertion-of-arguments"></a>

### `spotbugs/AA_ASSERTION_OF_ARGUMENTS`

A SpotBugs bad practice pattern, `AA_ASSERTION_OF_ARGUMENTS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Validate public arguments with Objects.requireNonNull or an explicit check that throws IllegalArgumentException; assert is skipped when assertions are off.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AA_ASSERTION_OF_ARGUMENTS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#aa-assertion-is-used-to-validate-an-argument-of-a-public-method-aa-assertion-of-arguments)

<a id="spotbugs-am-creates-empty-jar-file-entry"></a>

### `spotbugs/AM_CREATES_EMPTY_JAR_FILE_ENTRY`

A SpotBugs bad practice pattern, `AM_CREATES_EMPTY_JAR_FILE_ENTRY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write the entry's bytes between putNextEntry and closeEntry, or drop the entry if it is not needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AM_CREATES_EMPTY_JAR_FILE_ENTRY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#am-creates-an-empty-jar-file-entry-am-creates-empty-jar-file-entry)

<a id="spotbugs-am-creates-empty-zip-file-entry"></a>

### `spotbugs/AM_CREATES_EMPTY_ZIP_FILE_ENTRY`

A SpotBugs bad practice pattern, `AM_CREATES_EMPTY_ZIP_FILE_ENTRY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write the entry's bytes between putNextEntry and closeEntry, or drop the entry if it is not needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AM_CREATES_EMPTY_ZIP_FILE_ENTRY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#am-creates-an-empty-zip-file-entry-am-creates-empty-zip-file-entry)

<a id="spotbugs-ase-assertion-with-side-effect"></a>

### `spotbugs/ASE_ASSERTION_WITH_SIDE_EFFECT`

A SpotBugs security pattern, `ASE_ASSERTION_WITH_SIDE_EFFECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Run the state-changing call on its own line, store the result in a local, and assert on the local.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ASE_ASSERTION_WITH_SIDE_EFFECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ase-expression-in-assertion-may-produce-a-side-effect-ase-assertion-with-side-effect)

<a id="spotbugs-ase-assertion-with-side-effect-method"></a>

### `spotbugs/ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD`

A SpotBugs security pattern, `ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call the mutating method outside the assert, keep the result in a local, and assert on that local.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ase-method-invoked-in-assertion-may-produce-a-side-effect-ase-assertion-with-side-effect-method)

<a id="spotbugs-at-nonatomic-64bit-primitive"></a>

### `spotbugs/AT_NONATOMIC_64BIT_PRIMITIVE`

A SpotBugs multithreaded correctness pattern, `AT_NONATOMIC_64BIT_PRIMITIVE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the long or double field volatile, use AtomicLong, or guard every read and write with the same lock.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AT_NONATOMIC_64BIT_PRIMITIVE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#at-this-write-of-this-64-bit-primitive-variable-may-not-be-atomic-at-nonatomic-64bit-primitive)

<a id="spotbugs-at-nonatomic-operations-on-shared-variable"></a>

### `spotbugs/AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE`

A SpotBugs multithreaded correctness pattern, `AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use AtomicInteger or AtomicReference (incrementAndGet, updateAndGet), or hold one lock across the whole read-modify-write.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#at-operation-on-shared-variable-is-not-atomic-at-nonatomic-operations-on-shared-variable)

<a id="spotbugs-at-operation-sequence-on-concurrent-abstraction"></a>

### `spotbugs/AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION`

A SpotBugs multithreaded correctness pattern, `AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the check-then-act on the concurrent map with one atomic call: putIfAbsent, computeIfAbsent, compute or merge.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AT_OPERATION_SEQUENCE_ON_CONCURRENT_ABSTRACTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#at-sequence-of-calls-to-concurrent-abstraction-may-not-be-atomic-at-operation-sequence-on-concurrent-abstraction)

<a id="spotbugs-at-stale-thread-write-of-primitive"></a>

### `spotbugs/AT_STALE_THREAD_WRITE_OF_PRIMITIVE`

A SpotBugs multithreaded correctness pattern, `AT_STALE_THREAD_WRITE_OF_PRIMITIVE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the field volatile or an atomic type, or guard every read and write of it with the same lock.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AT_STALE_THREAD_WRITE_OF_PRIMITIVE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#at-this-write-of-this-shared-primitive-variable-may-not-be-visible-to-other-threads-at-stale-thread-write-of-primitive)

<a id="spotbugs-at-unsafe-resource-access-in-thread"></a>

### `spotbugs/AT_UNSAFE_RESOURCE_ACCESS_IN_THREAD`

A SpotBugs multithreaded correctness pattern, `AT_UNSAFE_RESOURCE_ACCESS_IN_THREAD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard the shared resource with one lock around each use, or open a separate instance per thread in try-with-resources.
- **Exception:** If this is intended, add `{"rule":"spotbugs/AT_UNSAFE_RESOURCE_ACCESS_IN_THREAD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#at-operation-on-resource-is-not-safe-in-a-multithreaded-context-at-unsafe-resource-access-in-thread)

<a id="spotbugs-bac-bad-applet-constructor"></a>

### `spotbugs/BAC_BAD_APPLET_CONSTRUCTOR`

A SpotBugs correctness pattern, `BAC_BAD_APPLET_CONSTRUCTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move the work that needs the AppletStub (getParameter, getCodeBase, getDocumentBase) out of the constructor into init().
- **Exception:** If this is intended, add `{"rule":"spotbugs/BAC_BAD_APPLET_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bac-bad-applet-constructor-relies-on-uninitialized-appletstub-bac-bad-applet-constructor)

<a id="spotbugs-bc-bad-cast-to-abstract-collection"></a>

### `spotbugs/BC_BAD_CAST_TO_ABSTRACT_COLLECTION`

A SpotBugs dodgy code pattern, `BC_BAD_CAST_TO_ABSTRACT_COLLECTION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the parameter or return type as List, Set or Map instead of Collection, or copy with List.copyOf(c) rather than casting.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_BAD_CAST_TO_ABSTRACT_COLLECTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-questionable-cast-to-abstract-collection-bc-bad-cast-to-abstract-collection)

<a id="spotbugs-bc-bad-cast-to-concrete-collection"></a>

### `spotbugs/BC_BAD_CAST_TO_CONCRETE_COLLECTION`

A SpotBugs dodgy code pattern, `BC_BAD_CAST_TO_CONCRETE_COLLECTION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the type as the interface (List, Set, Map) and drop the cast to ArrayList or HashMap.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_BAD_CAST_TO_CONCRETE_COLLECTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-questionable-cast-to-concrete-collection-bc-bad-cast-to-concrete-collection)

<a id="spotbugs-bc-equals-method-should-work-for-all-objects"></a>

### `spotbugs/BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS`

A SpotBugs bad practice pattern, `BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Start equals with a pattern-matching instanceof check and return false for other types instead of casting or throwing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_EQUALS_METHOD_SHOULD_WORK_FOR_ALL_OBJECTS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-equals-method-should-not-assume-anything-about-the-type-of-its-argument-bc-equals-method-should-work-for-all-objects)

<a id="spotbugs-bc-impossible-cast"></a>

### `spotbugs/BC_IMPOSSIBLE_CAST`

A SpotBugs correctness pattern, `BC_IMPOSSIBLE_CAST`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the cast or fix the variable's declared type so the cast can succeed; otherwise it always throws ClassCastException.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_IMPOSSIBLE_CAST","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-impossible-cast-bc-impossible-cast)

<a id="spotbugs-bc-impossible-cast-primitive-array"></a>

### `spotbugs/BC_IMPOSSIBLE_CAST_PRIMITIVE_ARRAY`

A SpotBugs correctness pattern, `BC_IMPOSSIBLE_CAST_PRIMITIVE_ARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Cast to the array type the value really has, or change the declared type; a primitive array never casts to another array type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_IMPOSSIBLE_CAST_PRIMITIVE_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-impossible-cast-involving-primitive-array-bc-impossible-cast-primitive-array)

<a id="spotbugs-bc-impossible-downcast"></a>

### `spotbugs/BC_IMPOSSIBLE_DOWNCAST`

A SpotBugs correctness pattern, `BC_IMPOSSIBLE_DOWNCAST`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Drop the downcast or build the value as the subtype; check the runtime type with instanceof pattern matching before casting.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_IMPOSSIBLE_DOWNCAST","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-impossible-downcast-bc-impossible-downcast)

<a id="spotbugs-bc-impossible-downcast-of-toarray"></a>

### `spotbugs/BC_IMPOSSIBLE_DOWNCAST_OF_TOARRAY`

A SpotBugs correctness pattern, `BC_IMPOSSIBLE_DOWNCAST_OF_TOARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call toArray(new String[0]) with a typed array argument instead of casting the Object[] result.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_IMPOSSIBLE_DOWNCAST_OF_TOARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-impossible-downcast-of-toarray-result-bc-impossible-downcast-of-toarray)

<a id="spotbugs-bc-impossible-instanceof"></a>

### `spotbugs/BC_IMPOSSIBLE_INSTANCEOF`

A SpotBugs correctness pattern, `BC_IMPOSSIBLE_INSTANCEOF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the instanceof test or fix the types; the compared types are unrelated, so the check is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_IMPOSSIBLE_INSTANCEOF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-instanceof-will-always-return-false-bc-impossible-instanceof)

<a id="spotbugs-bc-unconfirmed-cast"></a>

### `spotbugs/BC_UNCONFIRMED_CAST`

A SpotBugs dodgy code pattern, `BC_UNCONFIRMED_CAST`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard the cast with a pattern instanceof (if (o instanceof Foo foo)), or change the declared type so no cast is needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_UNCONFIRMED_CAST","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-unchecked-unconfirmed-cast-bc-unconfirmed-cast)

<a id="spotbugs-bc-unconfirmed-cast-of-return-value"></a>

### `spotbugs/BC_UNCONFIRMED_CAST_OF_RETURN_VALUE`

A SpotBugs dodgy code pattern, `BC_UNCONFIRMED_CAST_OF_RETURN_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the returned value with a pattern instanceof before using it as the subtype, or make the method return the subtype.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_UNCONFIRMED_CAST_OF_RETURN_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-unchecked-unconfirmed-cast-of-return-value-from-method-bc-unconfirmed-cast-of-return-value)

<a id="spotbugs-bc-vacuous-instanceof"></a>

### `spotbugs/BC_VACUOUS_INSTANCEOF`

A SpotBugs dodgy code pattern, `BC_VACUOUS_INSTANCEOF`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the instanceof test, since the static type already guarantees it; use == null if a null check was meant.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BC_VACUOUS_INSTANCEOF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bc-instanceof-will-always-return-true-bc-vacuous-instanceof)

<a id="spotbugs-bit-add-of-signed-byte"></a>

### `spotbugs/BIT_ADD_OF_SIGNED_BYTE`

A SpotBugs correctness pattern, `BIT_ADD_OF_SIGNED_BYTE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Mask the byte before combining: (b & 0xFF) in the addition or OR.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_ADD_OF_SIGNED_BYTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-bitwise-add-of-signed-byte-value-bit-add-of-signed-byte)

<a id="spotbugs-bit-and"></a>

### `spotbugs/BIT_AND`

A SpotBugs correctness pattern, `BIT_AND`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the mask or the compared constant so the test can match; then compare (flags & MASK) != 0 for a membership check.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_AND","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-incompatible-bit-masks-bit-and)

<a id="spotbugs-bit-and-zz"></a>

### `spotbugs/BIT_AND_ZZ`

A SpotBugs correctness pattern, `BIT_AND_ZZ`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** The mask is 0, so (e & 0) == 0 is always true: use the intended non-zero mask, or delete the test.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_AND_ZZ","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-check-to-see-if-0-0-bit-and-zz)

<a id="spotbugs-bit-ior"></a>

### `spotbugs/BIT_IOR`

A SpotBugs correctness pattern, `BIT_IOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use & to test bits, (flags & MASK) != 0, and parenthesize mixed expressions like (e & (A | B)) == C.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_IOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-incompatible-bit-masks-bit-ior)

<a id="spotbugs-bit-ior-of-signed-byte"></a>

### `spotbugs/BIT_IOR_OF_SIGNED_BYTE`

A SpotBugs correctness pattern, `BIT_IOR_OF_SIGNED_BYTE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Mask the byte before ORing it into a wider value: (b & 0xFF) \<\< 8 | (c & 0xFF).
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_IOR_OF_SIGNED_BYTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-bitwise-or-of-signed-byte-value-bit-ior-of-signed-byte)

<a id="spotbugs-bit-signed-check"></a>

### `spotbugs/BIT_SIGNED_CHECK`

A SpotBugs bad practice pattern, `BIT_SIGNED_CHECK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare the masked value against 0 with != 0, not > 0, because the sign bit makes > 0 wrong: (flags & MASK) != 0.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_SIGNED_CHECK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-check-for-sign-of-bitwise-operation-bit-signed-check)

<a id="spotbugs-bit-signed-check-high-bit"></a>

### `spotbugs/BIT_SIGNED_CHECK_HIGH_BIT`

A SpotBugs correctness pattern, `BIT_SIGNED_CHECK_HIGH_BIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test the bit with (x & MASK) != 0 instead of > 0, since the mask's high bit makes the result negative.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BIT_SIGNED_CHECK_HIGH_BIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bit-check-for-sign-of-bitwise-operation-involving-negative-number-bit-signed-check-high-bit)

<a id="spotbugs-boa-badly-overridden-adapter"></a>

### `spotbugs/BOA_BADLY_OVERRIDDEN_ADAPTER`

A SpotBugs correctness pattern, `BOA_BADLY_OVERRIDDEN_ADAPTER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the method signature so it overrides the listener adapter method, and add @Override so the compiler checks it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BOA_BADLY_OVERRIDDEN_ADAPTER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#boa-class-overrides-a-method-implemented-in-super-class-adapter-wrongly-boa-badly-overridden-adapter)

<a id="spotbugs-bshift-wrong-add-priority"></a>

### `spotbugs/BSHIFT_WRONG_ADD_PRIORITY`

A SpotBugs correctness pattern, `BSHIFT_WRONG_ADD_PRIORITY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add parentheses to say which you mean: (a \<\< 8) + b or a \<\< (8 + b); + binds tighter than \<\<.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BSHIFT_WRONG_ADD_PRIORITY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bshift-possible-bad-parsing-of-shift-operation-bshift-wrong-add-priority)

<a id="spotbugs-bx-boxing-immediately-unboxed"></a>

### `spotbugs/BX_BOXING_IMMEDIATELY_UNBOXED`

A SpotBugs performance pattern, `BX_BOXING_IMMEDIATELY_UNBOXED`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the primitive directly (Integer.parseInt, an int variable) instead of boxing a value and calling intValue() on it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BX_BOXING_IMMEDIATELY_UNBOXED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-primitive-value-is-boxed-and-then-immediately-unboxed-bx-boxing-immediately-unboxed)

<a id="spotbugs-bx-boxing-immediately-unboxed-to-perform-coercion"></a>

### `spotbugs/BX_BOXING_IMMEDIATELY_UNBOXED_TO_PERFORM_COERCION`

A SpotBugs performance pattern, `BX_BOXING_IMMEDIATELY_UNBOXED_TO_PERFORM_COERCION`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Convert with a cast such as (double) count instead of boxing and unboxing the value.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BX_BOXING_IMMEDIATELY_UNBOXED_TO_PERFORM_COERCION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-primitive-value-is-boxed-then-unboxed-to-perform-primitive-coercion-bx-boxing-immediately-unboxed-to-perform-coercion)

<a id="spotbugs-bx-unboxed-and-coerced-for-ternary-operator"></a>

### `spotbugs/BX_UNBOXED_AND_COERCED_FOR_TERNARY_OPERATOR`

A SpotBugs performance pattern, `BX_UNBOXED_AND_COERCED_FOR_TERNARY_OPERATOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give both ternary branches the same type, all boxed or all primitive, so no hidden unboxing or numeric promotion happens.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BX_UNBOXED_AND_COERCED_FOR_TERNARY_OPERATOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-primitive-value-is-unboxed-and-coerced-for-ternary-operator-bx-unboxed-and-coerced-for-ternary-operator)

<a id="spotbugs-bx-unboxing-immediately-reboxed"></a>

### `spotbugs/BX_UNBOXING_IMMEDIATELY_REBOXED`

A SpotBugs performance pattern, `BX_UNBOXING_IMMEDIATELY_REBOXED`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Keep the value as the boxed type and pass it along; do not call intValue() and box it again.
- **Exception:** If this is intended, add `{"rule":"spotbugs/BX_UNBOXING_IMMEDIATELY_REBOXED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-boxed-value-is-unboxed-and-then-immediately-reboxed-bx-unboxing-immediately-reboxed)

<a id="spotbugs-caa-covariant-array-element-store"></a>

### `spotbugs/CAA_COVARIANT_ARRAY_ELEMENT_STORE`

A SpotBugs correctness pattern, `CAA_COVARIANT_ARRAY_ELEMENT_STORE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use a List\<T> or an array of the exact element type so stores cannot hit ArrayStoreException.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CAA_COVARIANT_ARRAY_ELEMENT_STORE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#caa-possibly-incompatible-element-is-stored-in-covariant-array-caa-covariant-array-element-store)

<a id="spotbugs-caa-covariant-array-field"></a>

### `spotbugs/CAA_COVARIANT_ARRAY_FIELD`

A SpotBugs dodgy code pattern, `CAA_COVARIANT_ARRAY_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the field with the element type you actually store (String[], not Object[]), or hold a List instead of an array.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CAA_COVARIANT_ARRAY_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#caa-covariant-array-assignment-to-a-field-caa-covariant-array-field)

<a id="spotbugs-caa-covariant-array-local"></a>

### `spotbugs/CAA_COVARIANT_ARRAY_LOCAL`

A SpotBugs dodgy code pattern, `CAA_COVARIANT_ARRAY_LOCAL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the local with the element type you actually store (String[], not Object[]), or use a List.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CAA_COVARIANT_ARRAY_LOCAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#caa-covariant-array-assignment-to-a-local-variable-caa-covariant-array-local)

<a id="spotbugs-caa-covariant-array-return"></a>

### `spotbugs/CAA_COVARIANT_ARRAY_RETURN`

A SpotBugs dodgy code pattern, `CAA_COVARIANT_ARRAY_RETURN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the return type with the element type you actually return (String[], not Object[]), or return a List.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CAA_COVARIANT_ARRAY_RETURN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#caa-covariant-array-is-returned-from-the-method-caa-covariant-array-return)

<a id="spotbugs-cd-circular-dependency"></a>

### `spotbugs/CD_CIRCULAR_DEPENDENCY`

A SpotBugs dodgy code pattern, `CD_CIRCULAR_DEPENDENCY`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Break the cycle: move the shared logic into a third class or behind an interface that both classes depend on.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CD_CIRCULAR_DEPENDENCY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cd-test-for-circular-dependencies-among-classes-cd-circular-dependency)

<a id="spotbugs-ci-confused-inheritance"></a>

### `spotbugs/CI_CONFUSED_INHERITANCE`

A SpotBugs dodgy code pattern, `CI_CONFUSED_INHERITANCE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the protected member of the final class private, since nothing can inherit it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CI_CONFUSED_INHERITANCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ci-class-is-final-but-declares-protected-field-ci-confused-inheritance)

<a id="spotbugs-cn-idiom"></a>

### `spotbugs/CN_IDIOM`

A SpotBugs bad practice pattern, `CN_IDIOM`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove implements Cloneable and offer a copy constructor or static copy factory; if clone is needed, override it calling super.clone().
- **Exception:** If this is intended, add `{"rule":"spotbugs/CN_IDIOM","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cn-class-implements-cloneable-but-does-not-define-or-use-clone-method-cn-idiom)

<a id="spotbugs-cn-idiom-no-super-call"></a>

### `spotbugs/CN_IDIOM_NO_SUPER_CALL`

A SpotBugs bad practice pattern, `CN_IDIOM_NO_SUPER_CALL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Obtain the copy through super.clone() in clone, or drop clone and use a copy constructor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CN_IDIOM_NO_SUPER_CALL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cn-clone-method-does-not-call-super-clone-cn-idiom-no-super-call)

<a id="spotbugs-cn-implements-clone-but-not-cloneable"></a>

### `spotbugs/CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE`

A SpotBugs bad practice pattern, `CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace clone with a copy constructor or static factory, or declare implements Cloneable and call super.clone().
- **Exception:** If this is intended, add `{"rule":"spotbugs/CN_IMPLEMENTS_CLONE_BUT_NOT_CLONEABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cn-class-defines-clone-but-doesn-t-implement-cloneable-cn-implements-clone-but-not-cloneable)

<a id="spotbugs-cnt-rough-constant-value"></a>

### `spotbugs/CNT_ROUGH_CONSTANT_VALUE`

A SpotBugs bad practice pattern, `CNT_ROUGH_CONSTANT_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the exact constant, such as Math.PI or Math.E, instead of a rounded literal.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CNT_ROUGH_CONSTANT_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cnt-rough-value-of-known-constant-found-cnt-rough-constant-value)

<a id="spotbugs-co-abstract-self"></a>

### `spotbugs/CO_ABSTRACT_SELF`

A SpotBugs bad practice pattern, `CO_ABSTRACT_SELF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the abstract class implements Comparable\<ItsType>, so compareTo(ItsType) overrides it, and mark it @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CO_ABSTRACT_SELF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#co-abstract-class-defines-covariant-compareto-method-co-abstract-self)

<a id="spotbugs-co-compareto-incorrect-floating"></a>

### `spotbugs/CO_COMPARETO_INCORRECT_FLOATING`

A SpotBugs bad practice pattern, `CO_COMPARETO_INCORRECT_FLOATING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare floating-point values with Double.compare or Float.compare, not by subtracting or casting the difference to int.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CO_COMPARETO_INCORRECT_FLOATING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#co-compareto-compare-incorrectly-handles-float-or-double-value-co-compareto-incorrect-floating)

<a id="spotbugs-co-compareto-results-min-value"></a>

### `spotbugs/CO_COMPARETO_RESULTS_MIN_VALUE`

A SpotBugs bad practice pattern, `CO_COMPARETO_RESULTS_MIN_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return -1, 0 or 1, or use Integer.compare, instead of Integer.MIN_VALUE from compareTo.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CO_COMPARETO_RESULTS_MIN_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#co-compareto-compare-returns-integer-min-value-co-compareto-results-min-value)

<a id="spotbugs-co-self-no-object"></a>

### `spotbugs/CO_SELF_NO_OBJECT`

A SpotBugs bad practice pattern, `CO_SELF_NO_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare implements Comparable\<Foo>, so compareTo(Foo) overrides the interface method, and mark it @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CO_SELF_NO_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#co-covariant-compareto-method-defined-co-self-no-object)

<a id="spotbugs-ct-constructor-throw"></a>

### `spotbugs/CT_CONSTRUCTOR_THROW`

A SpotBugs bad practice pattern, `CT_CONSTRUCTOR_THROW`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the class final (records are), or validate in a static factory before a private constructor. Abstract class: move what throws into the subclass factory.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CT_CONSTRUCTOR_THROW","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ct-be-wary-of-letting-constructors-throw-exceptions-ct-constructor-throw)

<a id="spotbugs-cwo-closed-without-opened"></a>

### `spotbugs/CWO_CLOSED_WITHOUT_OPENED`

A SpotBugs multithreaded correctness pattern, `CWO_CLOSED_WITHOUT_OPENED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call lock() right before the try whose finally calls unlock(): lock.lock(); try { ... } finally { lock.unlock(); }.
- **Exception:** If this is intended, add `{"rule":"spotbugs/CWO_CLOSED_WITHOUT_OPENED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cwo-method-releases-lock-without-opening-it-cwo-closed-without-opened)

<a id="spotbugs-db-duplicate-branches"></a>

### `spotbugs/DB_DUPLICATE_BRANCHES`

A SpotBugs dodgy code pattern, `DB_DUPLICATE_BRANCHES`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Drop the condition and keep one copy of the code, or fix the branch that was meant to differ.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DB_DUPLICATE_BRANCHES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#db-method-uses-the-same-code-for-two-branches-db-duplicate-branches)

<a id="spotbugs-db-duplicate-switch-clauses"></a>

### `spotbugs/DB_DUPLICATE_SWITCH_CLAUSES`

A SpotBugs dodgy code pattern, `DB_DUPLICATE_SWITCH_CLAUSES`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Merge the identical cases into one arrow label (case A, B -> ...), or fix the clause that was meant to differ.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DB_DUPLICATE_SWITCH_CLAUSES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#db-method-uses-the-same-code-for-two-switch-clauses-db-duplicate-switch-clauses)

<a id="spotbugs-dc-doublecheck"></a>

### `spotbugs/DC_DOUBLECHECK`

A SpotBugs multithreaded correctness pattern, `DC_DOUBLECHECK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use an eager static final field or a holder class for lazy init, or make the field volatile; do not rely on an unsynchronized first check.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DC_DOUBLECHECK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dc-possible-double-check-of-field-dc-doublecheck)

<a id="spotbugs-dc-partially-constructed"></a>

### `spotbugs/DC_PARTIALLY_CONSTRUCTED`

A SpotBugs multithreaded correctness pattern, `DC_PARTIALLY_CONSTRUCTED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Build the object in a local variable and assign it to the field last, and make that field volatile.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DC_PARTIALLY_CONSTRUCTED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dc-possible-exposure-of-partially-initialized-object-dc-partially-constructed)

<a id="spotbugs-dcn-nullpointer-exception"></a>

### `spotbugs/DCN_NULLPOINTER_EXCEPTION`

A SpotBugs dodgy code pattern, `DCN_NULLPOINTER_EXCEPTION`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test the reference with an explicit null check, or Objects.requireNonNull at the entry, instead of catching NullPointerException.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DCN_NULLPOINTER_EXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dcn-nullpointerexception-caught-dcn-nullpointer-exception)

<a id="spotbugs-de-might-drop"></a>

### `spotbugs/DE_MIGHT_DROP`

A SpotBugs bad practice pattern, `DE_MIGHT_DROP`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Handle the exception: log it, return a failure value, or rethrow wrapped as new IllegalStateException(msg, e).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DE_MIGHT_DROP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#de-method-might-drop-exception-de-might-drop)

<a id="spotbugs-de-might-ignore"></a>

### `spotbugs/DE_MIGHT_IGNORE`

A SpotBugs bad practice pattern, `DE_MIGHT_IGNORE`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Handle the exception: log it, return a failure value, or rethrow wrapped as new IllegalStateException(msg, e).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DE_MIGHT_IGNORE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#de-method-might-ignore-exception-de-might-ignore)

<a id="spotbugs-dl-synchronization-on-boolean"></a>

### `spotbugs/DL_SYNCHRONIZATION_ON_BOOLEAN`

A SpotBugs multithreaded correctness pattern, `DL_SYNCHRONIZATION_ON_BOOLEAN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a private final Object lock = new Object() field instead of a Boolean.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DL_SYNCHRONIZATION_ON_BOOLEAN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dl-synchronization-on-boolean-dl-synchronization-on-boolean)

<a id="spotbugs-dl-synchronization-on-boxed-primitive"></a>

### `spotbugs/DL_SYNCHRONIZATION_ON_BOXED_PRIMITIVE`

A SpotBugs multithreaded correctness pattern, `DL_SYNCHRONIZATION_ON_BOXED_PRIMITIVE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a private final Object lock = new Object() field instead of a boxed number that may be shared.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DL_SYNCHRONIZATION_ON_BOXED_PRIMITIVE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dl-synchronization-on-boxed-primitive-dl-synchronization-on-boxed-primitive)

<a id="spotbugs-dl-synchronization-on-interned-string"></a>

### `spotbugs/DL_SYNCHRONIZATION_ON_INTERNED_STRING`

A SpotBugs multithreaded correctness pattern, `DL_SYNCHRONIZATION_ON_INTERNED_STRING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a private final Object lock = new Object() field instead of a String literal or interned string.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DL_SYNCHRONIZATION_ON_INTERNED_STRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dl-synchronization-on-interned-string-dl-synchronization-on-interned-string)

<a id="spotbugs-dl-synchronization-on-shared-constant"></a>

### `spotbugs/DL_SYNCHRONIZATION_ON_SHARED_CONSTANT`

A SpotBugs multithreaded correctness pattern, `DL_SYNCHRONIZATION_ON_SHARED_CONSTANT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a private final Object lock = new Object() field instead of a constant other code can also reach.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DL_SYNCHRONIZATION_ON_SHARED_CONSTANT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dl-synchronization-on-string-literal-dl-synchronization-on-shared-constant)

<a id="spotbugs-dl-synchronization-on-unshared-boxed-primitive"></a>

### `spotbugs/DL_SYNCHRONIZATION_ON_UNSHARED_BOXED_PRIMITIVE`

A SpotBugs multithreaded correctness pattern, `DL_SYNCHRONIZATION_ON_UNSHARED_BOXED_PRIMITIVE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a private final Object lock = new Object() field instead of a boxed number whose identity changes on reassignment.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DL_SYNCHRONIZATION_ON_UNSHARED_BOXED_PRIMITIVE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dl-synchronization-on-boxed-primitive-values-dl-synchronization-on-unshared-boxed-primitive)

<a id="spotbugs-dls-dead-local-increment-in-return"></a>

### `spotbugs/DLS_DEAD_LOCAL_INCREMENT_IN_RETURN`

A SpotBugs correctness pattern, `DLS_DEAD_LOCAL_INCREMENT_IN_RETURN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return the new value with return i + 1; or increment the field, not a local that is discarded.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_DEAD_LOCAL_INCREMENT_IN_RETURN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-useless-increment-in-return-statement-dls-dead-local-increment-in-return)

<a id="spotbugs-dls-dead-local-store"></a>

### `spotbugs/DLS_DEAD_LOCAL_STORE`

A SpotBugs dodgy code pattern, `DLS_DEAD_LOCAL_STORE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the assignment whose value is never read, or use the value; keep just the call if its side effect is needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_DEAD_LOCAL_STORE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-dead-store-to-local-variable-dls-dead-local-store)

<a id="spotbugs-dls-dead-local-store-in-return"></a>

### `spotbugs/DLS_DEAD_LOCAL_STORE_IN_RETURN`

A SpotBugs dodgy code pattern, `DLS_DEAD_LOCAL_STORE_IN_RETURN`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return the expression directly instead of assigning it to a local that is then not used.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_DEAD_LOCAL_STORE_IN_RETURN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-useless-assignment-in-return-statement-dls-dead-local-store-in-return)

<a id="spotbugs-dls-dead-local-store-of-null"></a>

### `spotbugs/DLS_DEAD_LOCAL_STORE_OF_NULL`

A SpotBugs dodgy code pattern, `DLS_DEAD_LOCAL_STORE_OF_NULL`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the assignment of null to the local; narrow the variable's scope so it goes out of scope by itself.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_DEAD_LOCAL_STORE_OF_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-dead-store-of-null-to-local-variable-dls-dead-local-store-of-null)

<a id="spotbugs-dls-dead-local-store-shadows-field"></a>

### `spotbugs/DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD`

A SpotBugs dodgy code pattern, `DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field as this.name, or rename the local so it no longer hides the field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_DEAD_LOCAL_STORE_SHADOWS_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-dead-store-to-local-variable-that-shadows-field-dls-dead-local-store-shadows-field)

<a id="spotbugs-dls-dead-store-of-class-literal"></a>

### `spotbugs/DLS_DEAD_STORE_OF_CLASS_LITERAL`

A SpotBugs correctness pattern, `DLS_DEAD_STORE_OF_CLASS_LITERAL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the unused assignment of the class literal; to force class initialization use Class.forName(name, true, loader).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_DEAD_STORE_OF_CLASS_LITERAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-dead-store-of-class-literal-dls-dead-store-of-class-literal)

<a id="spotbugs-dls-overwritten-increment"></a>

### `spotbugs/DLS_OVERWRITTEN_INCREMENT`

A SpotBugs correctness pattern, `DLS_OVERWRITTEN_INCREMENT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write i++ alone, not i = i++; the assignment overwrites the increment.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DLS_OVERWRITTEN_INCREMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dls-overwritten-increment-dls-overwritten-increment)

<a id="spotbugs-dm-boolean-ctor"></a>

### `spotbugs/DM_BOOLEAN_CTOR`

A SpotBugs performance pattern, `DM_BOOLEAN_CTOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** See the tool's documentation: [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-inefficient-boolean-constructor-use-boolean-valueof-instead-dm-boolean-ctor).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_BOOLEAN_CTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-inefficient-boolean-constructor-use-boolean-valueof-instead-dm-boolean-ctor)

<a id="spotbugs-dm-boxed-primitive-for-compare"></a>

### `spotbugs/DM_BOXED_PRIMITIVE_FOR_COMPARE`

A SpotBugs performance pattern, `DM_BOXED_PRIMITIVE_FOR_COMPARE`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare primitives with Integer.compare(a, b) or Double.compare(a, b) instead of boxing one side to call compareTo.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_BOXED_PRIMITIVE_FOR_COMPARE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-boxing-a-primitive-to-compare-dm-boxed-primitive-for-compare)

<a id="spotbugs-dm-boxed-primitive-for-parsing"></a>

### `spotbugs/DM_BOXED_PRIMITIVE_FOR_PARSING`

A SpotBugs performance pattern, `DM_BOXED_PRIMITIVE_FOR_PARSING`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call the primitive parser, such as Integer.parseInt(s), instead of Integer.valueOf(s) followed by intValue().
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_BOXED_PRIMITIVE_FOR_PARSING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-boxing-unboxing-to-parse-a-primitive-dm-boxed-primitive-for-parsing)

<a id="spotbugs-dm-boxed-primitive-tostring"></a>

### `spotbugs/DM_BOXED_PRIMITIVE_TOSTRING`

A SpotBugs performance pattern, `DM_BOXED_PRIMITIVE_TOSTRING`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call the static Integer.toString(x) or String.valueOf(x) instead of boxing the value to call toString().
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_BOXED_PRIMITIVE_TOSTRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-method-allocates-a-boxed-primitive-just-to-call-tostring-dm-boxed-primitive-tostring)

<a id="spotbugs-dm-convert-case"></a>

### `spotbugs/DM_CONVERT_CASE`

A SpotBugs internationalization pattern, `DM_CONVERT_CASE`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that depends on the default locale or encoding, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a locale: s.toUpperCase(Locale.ROOT) or s.toLowerCase(Locale.ROOT).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_CONVERT_CASE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-consider-using-locale-parameterized-version-of-invoked-method-dm-convert-case)

<a id="spotbugs-dm-default-encoding"></a>

### `spotbugs/DM_DEFAULT_ENCODING`

A SpotBugs internationalization pattern, `DM_DEFAULT_ENCODING`.

- **Labels:** reliability
- **Library versions:** `java` `<18.0.0`: the default charset follows the locale and the settings of the JVM (from 18 it is always UTF-8, unless the JVM is started with another -Dfile.encoding).
- **Why it is on:** SpotBugs reports code that depends on the default locale or encoding, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a charset explicitly, such as StandardCharsets.UTF_8 to getBytes, InputStreamReader, FileReader or new String.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_DEFAULT_ENCODING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-reliance-on-default-encoding-dm-default-encoding)

<a id="spotbugs-dm-exit"></a>

### `spotbugs/DM_EXIT`

A SpotBugs bad practice pattern, `DM_EXIT`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return a result or throw an exception and let main alone decide the exit status.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_EXIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-system-exit-dm-exit)

<a id="spotbugs-dm-fp-number-ctor"></a>

### `spotbugs/DM_FP_NUMBER_CTOR`

A SpotBugs performance pattern, `DM_FP_NUMBER_CTOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Double.valueOf(x) or Float.valueOf(x), or keep the primitive, instead of the Double or Float constructor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_FP_NUMBER_CTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-method-invokes-inefficient-floating-point-number-constructor-use-static-valueof-instead-dm-fp-number-ctor)

<a id="spotbugs-dm-gc"></a>

### `spotbugs/DM_GC`

A SpotBugs performance pattern, `DM_GC`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the System.gc() or Runtime.gc() call and let the JVM schedule collection.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_GC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-explicit-garbage-collection-extremely-dubious-except-in-benchmarking-code-dm-gc)

<a id="spotbugs-dm-invalid-min-max"></a>

### `spotbugs/DM_INVALID_MIN_MAX`

A SpotBugs correctness pattern, `DM_INVALID_MIN_MAX`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Swap the clamp so the lower bound goes in Math.max and the upper in Math.min: Math.max(lo, Math.min(hi, x)).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_INVALID_MIN_MAX","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-incorrect-combination-of-math-max-and-math-min-dm-invalid-min-max)

<a id="spotbugs-dm-monitor-wait-on-condition"></a>

### `spotbugs/DM_MONITOR_WAIT_ON_CONDITION`

A SpotBugs multithreaded correctness pattern, `DM_MONITOR_WAIT_ON_CONDITION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call await() on the Condition instead of wait(), which waits on the Condition object's own monitor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_MONITOR_WAIT_ON_CONDITION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-monitor-wait-called-on-condition-dm-monitor-wait-on-condition)

<a id="spotbugs-dm-new-for-getclass"></a>

### `spotbugs/DM_NEW_FOR_GETCLASS`

A SpotBugs performance pattern, `DM_NEW_FOR_GETCLASS`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write Foo.class, or call getClass() on an object you already have, instead of creating an object only to call getClass().
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_NEW_FOR_GETCLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-allocates-an-object-only-to-get-the-class-object-dm-new-for-getclass)

<a id="spotbugs-dm-nextint-via-nextdouble"></a>

### `spotbugs/DM_NEXTINT_VIA_NEXTDOUBLE`

A SpotBugs performance pattern, `DM_NEXTINT_VIA_NEXTDOUBLE`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call random.nextInt(n) instead of (int) (random.nextDouble() \* n).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_NEXTINT_VIA_NEXTDOUBLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-use-the-nextint-method-of-random-rather-than-nextdouble-to-generate-a-random-integer-dm-nextint-via-nextdouble)

<a id="spotbugs-dm-number-ctor"></a>

### `spotbugs/DM_NUMBER_CTOR`

A SpotBugs performance pattern, `DM_NUMBER_CTOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Integer.valueOf(x) or the primitive instead of new Integer(x), new Long(x) and similar constructors.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_NUMBER_CTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bx-method-invokes-inefficient-number-constructor-use-static-valueof-instead-dm-number-ctor)

<a id="spotbugs-dm-run-finalizers-on-exit"></a>

### `spotbugs/DM_RUN_FINALIZERS_ON_EXIT`

A SpotBugs bad practice pattern, `DM_RUN_FINALIZERS_ON_EXIT`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the call; register a shutdown hook with Runtime.addShutdownHook or use try-with-resources for cleanup.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_RUN_FINALIZERS_ON_EXIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-dangerous-method-runfinalizersonexit-dm-run-finalizers-on-exit)

<a id="spotbugs-dm-string-ctor"></a>

### `spotbugs/DM_STRING_CTOR`

A SpotBugs performance pattern, `DM_STRING_CTOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the String or literal directly; drop the new String(s) copy.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_STRING_CTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-inefficient-new-string-string-constructor-dm-string-ctor)

<a id="spotbugs-dm-string-tostring"></a>

### `spotbugs/DM_STRING_TOSTRING`

A SpotBugs performance pattern, `DM_STRING_TOSTRING`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the String itself; drop the toString() call on a String.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_STRING_TOSTRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-tostring-method-on-a-string-dm-string-tostring)

<a id="spotbugs-dm-string-void-ctor"></a>

### `spotbugs/DM_STRING_VOID_CTOR`

A SpotBugs performance pattern, `DM_STRING_VOID_CTOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write the empty literal "" instead of new String().
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_STRING_VOID_CTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-method-invokes-inefficient-new-string-constructor-dm-string-void-ctor)

<a id="spotbugs-dm-useless-thread"></a>

### `spotbugs/DM_USELESS_THREAD`

A SpotBugs multithreaded correctness pattern, `DM_USELESS_THREAD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the Thread a Runnable (new Thread(() -> work())), or submit the task to an ExecutorService.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DM_USELESS_THREAD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-a-thread-was-created-using-the-default-empty-run-method-dm-useless-thread)

<a id="spotbugs-dmi-annotation-is-not-visible-to-reflection"></a>

### `spotbugs/DMI_ANNOTATION_IS_NOT_VISIBLE_TO_REFLECTION`

A SpotBugs correctness pattern, `DMI_ANNOTATION_IS_NOT_VISIBLE_TO_REFLECTION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add @Retention(RetentionPolicy.RUNTIME) to the annotation type being looked up through reflection.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_ANNOTATION_IS_NOT_VISIBLE_TO_REFLECTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-cannot-use-reflection-to-check-for-presence-of-annotation-without-runtime-retention-dmi-annotation-is-not-visible-to-reflection)

<a id="spotbugs-dmi-arguments-wrong-order"></a>

### `spotbugs/DMI_ARGUMENTS_WRONG_ORDER`

A SpotBugs correctness pattern, `DMI_ARGUMENTS_WRONG_ORDER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass the arguments in the order the method declares them; swap the call's arguments.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_ARGUMENTS_WRONG_ORDER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-reversed-method-arguments-dmi-arguments-wrong-order)

<a id="spotbugs-dmi-bad-month"></a>

### `spotbugs/DMI_BAD_MONTH`

A SpotBugs correctness pattern, `DMI_BAD_MONTH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use java.time (LocalDate.of(2024, Month.MARCH, 1)) or Calendar.MARCH; Calendar months run 0 to 11.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_BAD_MONTH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-bad-constant-value-for-month-dmi-bad-month)

<a id="spotbugs-dmi-bigdecimal-constructed-from-double"></a>

### `spotbugs/DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE`

A SpotBugs correctness pattern, `DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Build it with BigDecimal.valueOf(d) or new BigDecimal("0.1") from a string, not new BigDecimal(double).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_BIGDECIMAL_CONSTRUCTED_FROM_DOUBLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-bigdecimal-constructed-from-double-that-isn-t-represented-precisely-dmi-bigdecimal-constructed-from-double)

<a id="spotbugs-dmi-blocking-methods-on-url"></a>

### `spotbugs/DMI_BLOCKING_METHODS_ON_URL`

A SpotBugs performance pattern, `DMI_BLOCKING_METHODS_ON_URL`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use java.net.URI for equals, hashCode and map keys; build a URL from the URI only when opening a connection.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_BLOCKING_METHODS_ON_URL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-the-equals-and-hashcode-methods-of-url-are-blocking-dmi-blocking-methods-on-url)

<a id="spotbugs-dmi-calling-next-from-hasnext"></a>

### `spotbugs/DMI_CALLING_NEXT_FROM_HASNEXT`

A SpotBugs correctness pattern, `DMI_CALLING_NEXT_FROM_HASNEXT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make hasNext() side-effect free; read ahead into a field and have next() return it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_CALLING_NEXT_FROM_HASNEXT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-hasnext-method-invokes-next-dmi-calling-next-from-hasnext)

<a id="spotbugs-dmi-collection-of-urls"></a>

### `spotbugs/DMI_COLLECTION_OF_URLS`

A SpotBugs performance pattern, `DMI_COLLECTION_OF_URLS`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store URI values in the Set or Map keys instead of URL, and convert with uri.toURL() only when connecting.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_COLLECTION_OF_URLS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-maps-and-sets-of-urls-can-be-performance-hogs-dmi-collection-of-urls)

<a id="spotbugs-dmi-collections-should-not-contain-themselves"></a>

### `spotbugs/DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES`

A SpotBugs correctness pattern, `DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a different collection to contains, remove, or containsAll; a collection is not an element of itself.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-collections-should-not-contain-themselves-dmi-collections-should-not-contain-themselves)

<a id="spotbugs-dmi-constant-db-password"></a>

### `spotbugs/DMI_CONSTANT_DB_PASSWORD`

A SpotBugs security pattern, `DMI_CONSTANT_DB_PASSWORD`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Read the database password from the environment or a secrets store at startup and pass it in as a parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_CONSTANT_DB_PASSWORD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-hardcoded-constant-database-password-dmi-constant-db-password)

<a id="spotbugs-dmi-doh"></a>

### `spotbugs/DMI_DOH`

A SpotBugs correctness pattern, `DMI_DOH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove or correct the call; with these arguments it has no effect or always fails.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_DOH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-d-oh-a-nonsensical-method-invocation-dmi-doh)

<a id="spotbugs-dmi-empty-db-password"></a>

### `spotbugs/DMI_EMPTY_DB_PASSWORD`

A SpotBugs security pattern, `DMI_EMPTY_DB_PASSWORD`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Configure a real database password from the environment or a secrets store and pass it in as a parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_EMPTY_DB_PASSWORD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-empty-database-password-dmi-empty-db-password)

<a id="spotbugs-dmi-entry-sets-may-reuse-entry-objects"></a>

### `spotbugs/DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS`

A SpotBugs bad practice pattern, `DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Copy each entry with Map.entry(e.getKey(), e.getValue()) before collecting it, or collect keys and values separately.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-adding-elements-of-an-entry-set-may-fail-due-to-reuse-of-entry-objects-dmi-entry-sets-may-reuse-entry-objects)

<a id="spotbugs-dmi-futile-attempt-to-change-maxpool-size-of-scheduled-thread-pool-executor"></a>

### `spotbugs/DMI_FUTILE_ATTEMPT_TO_CHANGE_MAXPOOL_SIZE_OF_SCHEDULED_THREAD_POOL_EXECUTOR`

A SpotBugs correctness pattern, `DMI_FUTILE_ATTEMPT_TO_CHANGE_MAXPOOL_SIZE_OF_SCHEDULED_THREAD_POOL_EXECUTOR`.

- **Labels:** bug, async
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call setCorePoolSize on the ScheduledThreadPoolExecutor; setMaximumPoolSize does nothing there.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_FUTILE_ATTEMPT_TO_CHANGE_MAXPOOL_SIZE_OF_SCHEDULED_THREAD_POOL_EXECUTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-futile-attempt-to-change-max-pool-size-of-scheduledthreadpoolexecutor-dmi-futile-attempt-to-change-maxpool-size-of-scheduled-thread-pool-executor)

<a id="spotbugs-dmi-hardcoded-absolute-filename"></a>

### `spotbugs/DMI_HARDCODED_ABSOLUTE_FILENAME`

A SpotBugs dodgy code pattern, `DMI_HARDCODED_ABSOLUTE_FILENAME`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Take the path as a parameter or a configuration value, or resolve it against Path.of with a relative or temp directory.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_HARDCODED_ABSOLUTE_FILENAME","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-code-contains-a-hard-coded-reference-to-an-absolute-pathname-dmi-hardcoded-absolute-filename)

<a id="spotbugs-dmi-invoking-hashcode-on-array"></a>

### `spotbugs/DMI_INVOKING_HASHCODE_ON_ARRAY`

A SpotBugs correctness pattern, `DMI_INVOKING_HASHCODE_ON_ARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Arrays.hashCode(array), or Arrays.deepHashCode for nested arrays.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_INVOKING_HASHCODE_ON_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-invocation-of-hashcode-on-an-array-dmi-invoking-hashcode-on-array)

<a id="spotbugs-dmi-invoking-tostring-on-anonymous-array"></a>

### `spotbugs/DMI_INVOKING_TOSTRING_ON_ANONYMOUS_ARRAY`

A SpotBugs correctness pattern, `DMI_INVOKING_TOSTRING_ON_ANONYMOUS_ARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Arrays.toString(new String[] {...}) or just pass the values to List.of.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_INVOKING_TOSTRING_ON_ANONYMOUS_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#useless-string-invocation-of-tostring-on-an-unnamed-array-dmi-invoking-tostring-on-anonymous-array)

<a id="spotbugs-dmi-invoking-tostring-on-array"></a>

### `spotbugs/DMI_INVOKING_TOSTRING_ON_ARRAY`

A SpotBugs correctness pattern, `DMI_INVOKING_TOSTRING_ON_ARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Arrays.toString(array), or Arrays.deepToString for nested arrays.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_INVOKING_TOSTRING_ON_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#useless-string-invocation-of-tostring-on-an-array-dmi-invoking-tostring-on-array)

<a id="spotbugs-dmi-long-bits-to-double-invoked-on-int"></a>

### `spotbugs/DMI_LONG_BITS_TO_DOUBLE_INVOKED_ON_INT`

A SpotBugs correctness pattern, `DMI_LONG_BITS_TO_DOUBLE_INVOKED_ON_INT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a long to Double.longBitsToDouble, or use Float.intBitsToFloat for an int.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_LONG_BITS_TO_DOUBLE_INVOKED_ON_INT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-double-longbitstodouble-invoked-on-an-int-dmi-long-bits-to-double-invoked-on-int)

<a id="spotbugs-dmi-misleading-substring"></a>

### `spotbugs/DMI_MISLEADING_SUBSTRING`

A SpotBugs dodgy code pattern, `DMI_MISLEADING_SUBSTRING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call toString() instead of substring(0).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_MISLEADING_SUBSTRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-invocation-of-substring-0-which-returns-the-same-as-tostring-dmi-misleading-substring)

<a id="spotbugs-dmi-nonserializable-object-written"></a>

### `spotbugs/DMI_NONSERIALIZABLE_OBJECT_WRITTEN`

A SpotBugs dodgy code pattern, `DMI_NONSERIALIZABLE_OBJECT_WRITTEN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the written class implement Serializable, or write a serializable copy (a record of the needed fields).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_NONSERIALIZABLE_OBJECT_WRITTEN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-non-serializable-object-written-to-objectoutput-dmi-nonserializable-object-written)

<a id="spotbugs-dmi-random-used-only-once"></a>

### `spotbugs/DMI_RANDOM_USED_ONLY_ONCE`

A SpotBugs bad practice pattern, `DMI_RANDOM_USED_ONLY_ONCE`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Create one Random and reuse it as a field, or call ThreadLocalRandom.current().nextInt(bound).
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_RANDOM_USED_ONLY_ONCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-random-object-created-and-used-only-once-dmi-random-used-only-once)

<a id="spotbugs-dmi-scheduled-thread-pool-executor-with-zero-core-threads"></a>

### `spotbugs/DMI_SCHEDULED_THREAD_POOL_EXECUTOR_WITH_ZERO_CORE_THREADS`

A SpotBugs correctness pattern, `DMI_SCHEDULED_THREAD_POOL_EXECUTOR_WITH_ZERO_CORE_THREADS`.

- **Labels:** bug, async
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give ScheduledThreadPoolExecutor a core pool size of at least 1, or use Executors.newSingleThreadScheduledExecutor().
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_SCHEDULED_THREAD_POOL_EXECUTOR_WITH_ZERO_CORE_THREADS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-creation-of-scheduledthreadpoolexecutor-with-zero-core-threads-dmi-scheduled-thread-pool-executor-with-zero-core-threads)

<a id="spotbugs-dmi-thread-passed-where-runnable-expected"></a>

### `spotbugs/DMI_THREAD_PASSED_WHERE_RUNNABLE_EXPECTED`

A SpotBugs dodgy code pattern, `DMI_THREAD_PASSED_WHERE_RUNNABLE_EXPECTED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a Runnable lambda or method reference to the executor or Thread constructor instead of a Thread object.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_THREAD_PASSED_WHERE_RUNNABLE_EXPECTED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-thread-passed-where-runnable-expected-dmi-thread-passed-where-runnable-expected)

<a id="spotbugs-dmi-unsupported-method"></a>

### `spotbugs/DMI_UNSUPPORTED_METHOD`

A SpotBugs dodgy code pattern, `DMI_UNSUPPORTED_METHOD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call the supported API instead of the method that always throws UnsupportedOperationException.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_UNSUPPORTED_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-call-to-unsupported-method-dmi-unsupported-method)

<a id="spotbugs-dmi-useless-substring"></a>

### `spotbugs/DMI_USELESS_SUBSTRING`

A SpotBugs dodgy code pattern, `DMI_USELESS_SUBSTRING`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the original String directly instead of substring(0), which returns the same content.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_USELESS_SUBSTRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-invocation-of-substring-0-which-returns-the-original-value-dmi-useless-substring)

<a id="spotbugs-dmi-using-removeall-to-clear-collection"></a>

### `spotbugs/DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION`

A SpotBugs bad practice pattern, `DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call clear() on the collection instead of removeAll(sameCollection).
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-don-t-use-removeall-to-clear-a-collection-dmi-using-removeall-to-clear-collection)

<a id="spotbugs-dmi-vacuous-call-to-easymock-method"></a>

### `spotbugs/DMI_VACUOUS_CALL_TO_EASYMOCK_METHOD`

A SpotBugs correctness pattern, `DMI_VACUOUS_CALL_TO_EASYMOCK_METHOD`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass the mock object to replay, verify or reset; with no mock argument the call does nothing. Prefer Mockito.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_VACUOUS_CALL_TO_EASYMOCK_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dm-useless-vacuous-call-to-easymock-method-dmi-vacuous-call-to-easymock-method)

<a id="spotbugs-dmi-vacuous-self-collection-call"></a>

### `spotbugs/DMI_VACUOUS_SELF_COLLECTION_CALL`

A SpotBugs correctness pattern, `DMI_VACUOUS_SELF_COLLECTION_CALL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the call or pass a different collection; calling containsAll, removeAll or retainAll with itself does nothing useful.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DMI_VACUOUS_SELF_COLLECTION_CALL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dmi-vacuous-call-to-collections-dmi-vacuous-self-collection-call)

<a id="spotbugs-dp-create-classloader-inside-do-privileged"></a>

### `spotbugs/DP_CREATE_CLASSLOADER_INSIDE_DO_PRIVILEGED`

A SpotBugs malicious code vulnerability pattern, `DP_CREATE_CLASSLOADER_INSIDE_DO_PRIVILEGED`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the existing context or application class loader instead of creating one; do not wrap it in AccessController, which is deprecated for removal.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DP_CREATE_CLASSLOADER_INSIDE_DO_PRIVILEGED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dp-classloaders-should-only-be-created-inside-doprivileged-block-dp-create-classloader-inside-do-privileged)

<a id="spotbugs-dp-do-inside-do-privileged"></a>

### `spotbugs/DP_DO_INSIDE_DO_PRIVILEGED`

A SpotBugs malicious code vulnerability pattern, `DP_DO_INSIDE_DO_PRIVILEGED`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Avoid setAccessible and other reflective access; use the public API or MethodHandles.privateLookupIn. Do not add AccessController, which is deprecated.
- **Exception:** If this is intended, add `{"rule":"spotbugs/DP_DO_INSIDE_DO_PRIVILEGED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#dp-method-invoked-that-should-be-only-be-invoked-inside-a-doprivileged-block-dp-do-inside-do-privileged)

<a id="spotbugs-ec-array-and-nonarray"></a>

### `spotbugs/EC_ARRAY_AND_NONARRAY`

A SpotBugs correctness pattern, `EC_ARRAY_AND_NONARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare values of the same kind; use Arrays.equals(a, b) for arrays, never array.equals(object).
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_ARRAY_AND_NONARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-equals-used-to-compare-array-and-nonarray-ec-array-and-nonarray)

<a id="spotbugs-ec-bad-array-compare"></a>

### `spotbugs/EC_BAD_ARRAY_COMPARE`

A SpotBugs correctness pattern, `EC_BAD_ARRAY_COMPARE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Arrays.equals(a, b), or Arrays.deepEquals for nested arrays, not array.equals(other).
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_BAD_ARRAY_COMPARE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-invocation-of-equals-on-an-array-which-is-equivalent-to-ec-bad-array-compare)

<a id="spotbugs-ec-incompatible-array-compare"></a>

### `spotbugs/EC_INCOMPATIBLE_ARRAY_COMPARE`

A SpotBugs correctness pattern, `EC_INCOMPATIBLE_ARRAY_COMPARE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare arrays of the same element type with Arrays.equals; arrays of different types are never equal.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_INCOMPATIBLE_ARRAY_COMPARE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-equals-used-to-compare-incompatible-arrays-ec-incompatible-array-compare)

<a id="spotbugs-ec-null-arg"></a>

### `spotbugs/EC_NULL_ARG`

A SpotBugs correctness pattern, `EC_NULL_ARG`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the equals(null) call; use x == null for a null test.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_NULL_ARG","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-call-to-equals-null-ec-null-arg)

<a id="spotbugs-ec-unrelated-class-and-interface"></a>

### `spotbugs/EC_UNRELATED_CLASS_AND_INTERFACE`

A SpotBugs correctness pattern, `EC_UNRELATED_CLASS_AND_INTERFACE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare values of related types, or fix the declared types; equals between the class and interface is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_UNRELATED_CLASS_AND_INTERFACE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-call-to-equals-comparing-unrelated-class-and-interface-ec-unrelated-class-and-interface)

<a id="spotbugs-ec-unrelated-interfaces"></a>

### `spotbugs/EC_UNRELATED_INTERFACES`

A SpotBugs correctness pattern, `EC_UNRELATED_INTERFACES`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare values of related types, or fix the declared types; no class implements both interfaces, so equals is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_UNRELATED_INTERFACES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-call-to-equals-comparing-different-interface-types-ec-unrelated-interfaces)

<a id="spotbugs-ec-unrelated-types"></a>

### `spotbugs/EC_UNRELATED_TYPES`

A SpotBugs correctness pattern, `EC_UNRELATED_TYPES`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare values of the same type, or convert one side first; equals on unrelated types is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_UNRELATED_TYPES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-call-to-equals-comparing-different-types-ec-unrelated-types)

<a id="spotbugs-ec-unrelated-types-using-pointer-equality"></a>

### `spotbugs/EC_UNRELATED_TYPES_USING_POINTER_EQUALITY`

A SpotBugs correctness pattern, `EC_UNRELATED_TYPES_USING_POINTER_EQUALITY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare values of related types, or fix the declared types; == between unrelated types is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EC_UNRELATED_TYPES_USING_POINTER_EQUALITY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ec-using-pointer-equality-to-compare-different-types-ec-unrelated-types-using-pointer-equality)

<a id="spotbugs-ei-expose-buf"></a>

### `spotbugs/EI_EXPOSE_BUF`

A SpotBugs malicious code vulnerability pattern, `EI_EXPOSE_BUF`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return buf.asReadOnlyBuffer() or a copy instead of the stored buffer.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EI_EXPOSE_BUF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ei-may-expose-internal-representation-by-returning-a-buffer-sharing-non-public-data-ei-expose-buf)

<a id="spotbugs-ei-expose-buf2"></a>

### `spotbugs/EI_EXPOSE_BUF2`

A SpotBugs malicious code vulnerability pattern, `EI_EXPOSE_BUF2`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store buf.asReadOnlyBuffer() or a copy of the buffer instead of the caller's buffer.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EI_EXPOSE_BUF2","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ei2-may-expose-internal-representation-by-creating-a-buffer-which-incorporates-reference-to-array-ei-expose-buf2)

<a id="spotbugs-ei-expose-rep"></a>

### `spotbugs/EI_EXPOSE_REP`

A SpotBugs malicious code vulnerability pattern, `EI_EXPOSE_REP`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return a copy at the return statement: List.copyOf(items), Map.copyOf(m), array.clone(); returning a shared collaborator is the exception case.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EI_EXPOSE_REP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ei-may-expose-internal-representation-by-returning-reference-to-mutable-object-ei-expose-rep)

<a id="spotbugs-ei-expose-rep2"></a>

### `spotbugs/EI_EXPOSE_REP2`

A SpotBugs malicious code vulnerability pattern, `EI_EXPOSE_REP2`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store a copy of caller data (List.copyOf, array.clone(), Instant for Date), in a record's compact constructor; shared injected collaborators are the exception.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EI_EXPOSE_REP2","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ei2-may-expose-internal-representation-by-incorporating-reference-to-mutable-object-ei-expose-rep2)

<a id="spotbugs-ei-expose-static-buf2"></a>

### `spotbugs/EI_EXPOSE_STATIC_BUF2`

A SpotBugs malicious code vulnerability pattern, `EI_EXPOSE_STATIC_BUF2`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store a read-only or copied buffer in the static field, not the caller's buffer.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EI_EXPOSE_STATIC_BUF2","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-may-expose-internal-static-state-by-creating-a-buffer-which-stores-an-external-array-into-a-static-field-ei-expose-static-buf2)

<a id="spotbugs-ei-expose-static-rep2"></a>

### `spotbugs/EI_EXPOSE_STATIC_REP2`

A SpotBugs malicious code vulnerability pattern, `EI_EXPOSE_STATIC_REP2`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store an immutable copy such as List.copyOf(items) in the static field, not the caller's object.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EI_EXPOSE_STATIC_REP2","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-may-expose-internal-static-state-by-storing-a-mutable-object-into-a-static-field-ei-expose-static-rep2)

<a id="spotbugs-env-use-property-instead-of-env"></a>

### `spotbugs/ENV_USE_PROPERTY_INSTEAD_OF_ENV`

A SpotBugs bad practice pattern, `ENV_USE_PROPERTY_INSTEAD_OF_ENV`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Read a system property with System.getProperty, or take the setting through a config parameter instead of System.getenv.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ENV_USE_PROPERTY_INSTEAD_OF_ENV","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#env-it-is-preferable-to-use-portable-java-property-instead-of-environment-variable-env-use-property-instead-of-env)

<a id="spotbugs-eos-bad-end-of-stream-check"></a>

### `spotbugs/EOS_BAD_END_OF_STREAM_CHECK`

A SpotBugs correctness pattern, `EOS_BAD_END_OF_STREAM_CHECK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store read() in an int and compare that with -1 before casting to byte or char.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EOS_BAD_END_OF_STREAM_CHECK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eos-data-read-is-converted-before-comparison-to-1-eos-bad-end-of-stream-check)

<a id="spotbugs-eq-abstract-self"></a>

### `spotbugs/EQ_ABSTRACT_SELF`

A SpotBugs bad practice pattern, `EQ_ABSTRACT_SELF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare equals(Object) in the abstract class, or implement it there, instead of an abstract equals taking the class type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_ABSTRACT_SELF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-abstract-class-defines-covariant-equals-method-eq-abstract-self)

<a id="spotbugs-eq-always-false"></a>

### `spotbugs/EQ_ALWAYS_FALSE`

A SpotBugs correctness pattern, `EQ_ALWAYS_FALSE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare the fields that define equality in equals; do not return false unconditionally.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_ALWAYS_FALSE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-always-returns-false-eq-always-false)

<a id="spotbugs-eq-always-true"></a>

### `spotbugs/EQ_ALWAYS_TRUE`

A SpotBugs correctness pattern, `EQ_ALWAYS_TRUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare the fields that define equality in equals; do not return true unconditionally.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_ALWAYS_TRUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-always-returns-true-eq-always-true)

<a id="spotbugs-eq-check-for-operand-not-compatible-with-this"></a>

### `spotbugs/EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS`

A SpotBugs bad practice pattern, `EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare only with arguments that are instances of this class: use if (!(o instanceof Foo other)) return false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_CHECK_FOR_OPERAND_NOT_COMPATIBLE_WITH_THIS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-checks-for-incompatible-operand-eq-check-for-operand-not-compatible-with-this)

<a id="spotbugs-eq-compareto-use-object-equals"></a>

### `spotbugs/EQ_COMPARETO_USE_OBJECT_EQUALS`

A SpotBugs bad practice pattern, `EQ_COMPARETO_USE_OBJECT_EQUALS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Override equals so it agrees with compareTo, for example return o instanceof Foo f && compareTo(f) == 0.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_COMPARETO_USE_OBJECT_EQUALS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-class-defines-compareto-and-uses-object-equals-eq-compareto-use-object-equals)

<a id="spotbugs-eq-comparing-class-names"></a>

### `spotbugs/EQ_COMPARING_CLASS_NAMES`

A SpotBugs correctness pattern, `EQ_COMPARING_CLASS_NAMES`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare classes with getClass() != o.getClass(), not by class name strings.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_COMPARING_CLASS_NAMES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-compares-class-names-rather-than-class-objects-eq-comparing-class-names)

<a id="spotbugs-eq-doesnt-override-equals"></a>

### `spotbugs/EQ_DOESNT_OVERRIDE_EQUALS`

A SpotBugs dodgy code pattern, `EQ_DOESNT_OVERRIDE_EQUALS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Override equals and hashCode in the subclass to include its added fields, or hold the superclass as a field instead of extending it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_DOESNT_OVERRIDE_EQUALS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-class-doesn-t-override-equals-in-superclass-eq-doesnt-override-equals)

<a id="spotbugs-eq-dont-define-equals-for-enum"></a>

### `spotbugs/EQ_DONT_DEFINE_EQUALS_FOR_ENUM`

A SpotBugs correctness pattern, `EQ_DONT_DEFINE_EQUALS_FOR_ENUM`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the equals override in the enum; enum constants are compared by ==.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_DONT_DEFINE_EQUALS_FOR_ENUM","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-covariant-equals-method-defined-for-enum-eq-dont-define-equals-for-enum)

<a id="spotbugs-eq-getclass-and-class-constant"></a>

### `spotbugs/EQ_GETCLASS_AND_CLASS_CONSTANT`

A SpotBugs bad practice pattern, `EQ_GETCLASS_AND_CLASS_CONSTANT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the class final or compare with getClass() == o.getClass(), so a subclass does not break equals symmetry.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_GETCLASS_AND_CLASS_CONSTANT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-fails-for-subtypes-eq-getclass-and-class-constant)

<a id="spotbugs-eq-other-no-object"></a>

### `spotbugs/EQ_OTHER_NO_OBJECT`

A SpotBugs correctness pattern, `EQ_OTHER_NO_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Change the parameter to Object: public boolean equals(Object o), then cast after an instanceof check.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_OTHER_NO_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-defined-that-doesn-t-override-equals-object-eq-other-no-object)

<a id="spotbugs-eq-other-use-object"></a>

### `spotbugs/EQ_OTHER_USE_OBJECT`

A SpotBugs correctness pattern, `EQ_OTHER_USE_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the differently named equals with public boolean equals(Object o).
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_OTHER_USE_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-defined-that-doesn-t-override-object-equals-object-eq-other-use-object)

<a id="spotbugs-eq-overriding-equals-not-symmetric"></a>

### `spotbugs/EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC`

A SpotBugs correctness pattern, `EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make equals symmetric: compare getClass() on both sides, or make equals final in the base class.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-equals-method-overrides-equals-in-superclass-and-may-not-be-symmetric-eq-overriding-equals-not-symmetric)

<a id="spotbugs-eq-self-no-object"></a>

### `spotbugs/EQ_SELF_NO_OBJECT`

A SpotBugs bad practice pattern, `EQ_SELF_NO_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Override equals(Object) with the exact signature and mark it @Override instead of equals taking the class type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_SELF_NO_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-covariant-equals-method-defined-eq-self-no-object)

<a id="spotbugs-eq-self-use-object"></a>

### `spotbugs/EQ_SELF_USE_OBJECT`

A SpotBugs correctness pattern, `EQ_SELF_USE_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Change equals(Foo) to public boolean equals(Object o) with an instanceof check and @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_SELF_USE_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-covariant-equals-method-defined-object-equals-object-inherited-eq-self-use-object)

<a id="spotbugs-eq-unusual"></a>

### `spotbugs/EQ_UNUSUAL`

A SpotBugs dodgy code pattern, `EQ_UNUSUAL`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write equals(Object) in the standard form: pattern instanceof check, then compare the fields with Objects.equals, or use a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/EQ_UNUSUAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#eq-unusual-equals-method-eq-unusual)

<a id="spotbugs-es-comparing-parameter-string-with-eq"></a>

### `spotbugs/ES_COMPARING_PARAMETER_STRING_WITH_EQ`

A SpotBugs bad practice pattern, `ES_COMPARING_PARAMETER_STRING_WITH_EQ`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare strings with equals: CONSTANT.equals(param) or Objects.equals(a, b).
- **Exception:** If this is intended, add `{"rule":"spotbugs/ES_COMPARING_PARAMETER_STRING_WITH_EQ","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#es-comparison-of-string-parameter-using-or-es-comparing-parameter-string-with-eq)

<a id="spotbugs-es-comparing-strings-with-eq"></a>

### `spotbugs/ES_COMPARING_STRINGS_WITH_EQ`

A SpotBugs bad practice pattern, `ES_COMPARING_STRINGS_WITH_EQ`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare strings with equals: CONSTANT.equals(s) or Objects.equals(a, b).
- **Exception:** If this is intended, add `{"rule":"spotbugs/ES_COMPARING_STRINGS_WITH_EQ","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#es-comparison-of-string-objects-using-or-es-comparing-strings-with-eq)

<a id="spotbugs-esync-empty-sync"></a>

### `spotbugs/ESync_EMPTY_SYNC`

A SpotBugs multithreaded correctness pattern, `ESync_EMPTY_SYNC`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the empty synchronized block, or move the code it was meant to protect inside it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ESync_EMPTY_SYNC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#esync-empty-synchronized-block-esync-empty-sync)

<a id="spotbugs-fb-missing-expected-warning"></a>

### `spotbugs/FB_MISSING_EXPECTED_WARNING`

A SpotBugs correctness pattern, `FB_MISSING_EXPECTED_WARNING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the stale @ExpectWarning annotation or restore the code that triggers the expected warning.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FB_MISSING_EXPECTED_WARNING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fb-missing-expected-or-desired-warning-from-spotbugs-fb-missing-expected-warning)

<a id="spotbugs-fb-unexpected-warning"></a>

### `spotbugs/FB_UNEXPECTED_WARNING`

A SpotBugs correctness pattern, `FB_UNEXPECTED_WARNING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the code that triggers the warning, or remove the @NoWarning annotation if the warning is accepted.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FB_UNEXPECTED_WARNING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fb-unexpected-undesired-warning-from-spotbugs-fb-unexpected-warning)

<a id="spotbugs-fe-floating-point-equality"></a>

### `spotbugs/FE_FLOATING_POINT_EQUALITY`

A SpotBugs dodgy code pattern, `FE_FLOATING_POINT_EQUALITY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare doubles with Math.abs(a - b) \< EPSILON, or use BigDecimal.compareTo for exact values.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FE_FLOATING_POINT_EQUALITY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fe-test-for-floating-point-equality-fe-floating-point-equality)

<a id="spotbugs-fe-test-if-equal-to-not-a-number"></a>

### `spotbugs/FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER`

A SpotBugs correctness pattern, `FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test with Double.isNaN(x) (or Float.isNaN); x == Double.NaN is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fe-doomed-test-for-equality-to-nan-fe-test-if-equal-to-not-a-number)

<a id="spotbugs-fi-empty"></a>

### `spotbugs/FI_EMPTY`

A SpotBugs bad practice pattern, `FI_EMPTY`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the empty finalize method; use try-with-resources or java.lang.ref.Cleaner for cleanup.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_EMPTY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-empty-finalizer-should-be-deleted-fi-empty)

<a id="spotbugs-fi-explicit-invocation"></a>

### `spotbugs/FI_EXPLICIT_INVOCATION`

A SpotBugs bad practice pattern, `FI_EXPLICIT_INVOCATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the direct finalize() call and expose an explicit close() method that implements AutoCloseable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_EXPLICIT_INVOCATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-explicit-invocation-of-finalizer-fi-explicit-invocation)

<a id="spotbugs-fi-finalizer-nulls-fields"></a>

### `spotbugs/FI_FINALIZER_NULLS_FIELDS`

A SpotBugs bad practice pattern, `FI_FINALIZER_NULLS_FIELDS`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the finalizer; nulling fields does nothing for the garbage collector.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_FINALIZER_NULLS_FIELDS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-nulls-fields-fi-finalizer-nulls-fields)

<a id="spotbugs-fi-finalizer-only-nulls-fields"></a>

### `spotbugs/FI_FINALIZER_ONLY_NULLS_FIELDS`

A SpotBugs bad practice pattern, `FI_FINALIZER_ONLY_NULLS_FIELDS`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the finalizer; nulling fields does nothing for the garbage collector.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_FINALIZER_ONLY_NULLS_FIELDS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-only-nulls-fields-fi-finalizer-only-nulls-fields)

<a id="spotbugs-fi-missing-super-call"></a>

### `spotbugs/FI_MISSING_SUPER_CALL`

A SpotBugs bad practice pattern, `FI_MISSING_SUPER_CALL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete finalize and use AutoCloseable or Cleaner; if it stays, end it with super.finalize() in a finally block.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_MISSING_SUPER_CALL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-does-not-call-superclass-finalizer-fi-missing-super-call)

<a id="spotbugs-fi-nullify-super"></a>

### `spotbugs/FI_NULLIFY_SUPER`

A SpotBugs bad practice pattern, `FI_NULLIFY_SUPER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the finalizer that suppresses the superclass finalizer; cleanup belongs in AutoCloseable or Cleaner.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_NULLIFY_SUPER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-nullifies-superclass-finalizer-fi-nullify-super)

<a id="spotbugs-fi-public-should-be-protected"></a>

### `spotbugs/FI_PUBLIC_SHOULD_BE_PROTECTED`

A SpotBugs malicious code vulnerability pattern, `FI_PUBLIC_SHOULD_BE_PROTECTED`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete finalize and use AutoCloseable or Cleaner; do not widen it to public.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_PUBLIC_SHOULD_BE_PROTECTED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-should-be-protected-not-public-fi-public-should-be-protected)

<a id="spotbugs-fi-useless"></a>

### `spotbugs/FI_USELESS`

A SpotBugs bad practice pattern, `FI_USELESS`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** See the tool's documentation: [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-does-nothing-but-call-superclass-finalizer-fi-useless).
- **Exception:** If this is intended, add `{"rule":"spotbugs/FI_USELESS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fi-finalizer-does-nothing-but-call-superclass-finalizer-fi-useless)

<a id="spotbugs-fl-floats-as-loop-counters"></a>

### `spotbugs/FL_FLOATS_AS_LOOP_COUNTERS`

A SpotBugs correctness pattern, `FL_FLOATS_AS_LOOP_COUNTERS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Loop on an int counter and compute the float value from it: for (int i = 0; i \< n; i++) { double x = i \* step; }.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FL_FLOATS_AS_LOOP_COUNTERS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fl-do-not-use-floating-point-variables-as-loop-counters-fl-floats-as-loop-counters)

<a id="spotbugs-fl-math-using-float-precision"></a>

### `spotbugs/FL_MATH_USING_FLOAT_PRECISION`

A SpotBugs correctness pattern, `FL_MATH_USING_FLOAT_PRECISION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use double for the arithmetic, or BigDecimal when exact decimals matter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FL_MATH_USING_FLOAT_PRECISION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fl-method-performs-math-using-floating-point-precision-fl-math-using-float-precision)

<a id="spotbugs-fs-bad-date-format-flag-combo"></a>

### `spotbugs/FS_BAD_DATE_FORMAT_FLAG_COMBO`

A SpotBugs bad practice pattern, `FS_BAD_DATE_FORMAT_FLAG_COMBO`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the pattern letters: pair h or K with a, use H without a, and yyyy (not YYYY) with MM and dd; build it with DateTimeFormatter.ofPattern.
- **Exception:** If this is intended, add `{"rule":"spotbugs/FS_BAD_DATE_FORMAT_FLAG_COMBO","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fs-date-format-strings-may-lead-to-unexpected-behavior-fs-bad-date-format-flag-combo)

<a id="spotbugs-gc-unchecked-type-in-generic-call"></a>

### `spotbugs/GC_UNCHECKED_TYPE_IN_GENERIC_CALL`

A SpotBugs bad practice pattern, `GC_UNCHECKED_TYPE_IN_GENERIC_CALL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass an argument of the collection's element type to contains, remove or get, or fix the declared generic type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/GC_UNCHECKED_TYPE_IN_GENERIC_CALL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#gc-unchecked-type-in-generic-call-gc-unchecked-type-in-generic-call)

<a id="spotbugs-gc-unrelated-types"></a>

### `spotbugs/GC_UNRELATED_TYPES`

A SpotBugs correctness pattern, `GC_UNRELATED_TYPES`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass an argument of the collection's element or key type to contains, remove or get; unrelated types never match.
- **Exception:** If this is intended, add `{"rule":"spotbugs/GC_UNRELATED_TYPES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#gc-no-relationship-between-generic-parameter-and-method-argument-gc-unrelated-types)

<a id="spotbugs-he-equals-no-hashcode"></a>

### `spotbugs/HE_EQUALS_NO_HASHCODE`

A SpotBugs bad practice pattern, `HE_EQUALS_NO_HASHCODE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add hashCode that uses the same fields as equals: return Objects.hash(a, b), or make the class a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_EQUALS_NO_HASHCODE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-class-defines-equals-but-not-hashcode-he-equals-no-hashcode)

<a id="spotbugs-he-equals-use-hashcode"></a>

### `spotbugs/HE_EQUALS_USE_HASHCODE`

A SpotBugs bad practice pattern, `HE_EQUALS_USE_HASHCODE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add hashCode that uses the same fields as equals: return Objects.hash(a, b), or make the class a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_EQUALS_USE_HASHCODE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-class-defines-equals-and-uses-object-hashcode-he-equals-use-hashcode)

<a id="spotbugs-he-hashcode-no-equals"></a>

### `spotbugs/HE_HASHCODE_NO_EQUALS`

A SpotBugs bad practice pattern, `HE_HASHCODE_NO_EQUALS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add an equals method over the same fields that hashCode uses, or make the class a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_HASHCODE_NO_EQUALS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-class-defines-hashcode-but-not-equals-he-hashcode-no-equals)

<a id="spotbugs-he-hashcode-use-object-equals"></a>

### `spotbugs/HE_HASHCODE_USE_OBJECT_EQUALS`

A SpotBugs bad practice pattern, `HE_HASHCODE_USE_OBJECT_EQUALS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add an equals method over the same fields that hashCode uses, or make the class a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_HASHCODE_USE_OBJECT_EQUALS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-class-defines-hashcode-and-uses-object-equals-he-hashcode-use-object-equals)

<a id="spotbugs-he-inherits-equals-use-hashcode"></a>

### `spotbugs/HE_INHERITS_EQUALS_USE_HASHCODE`

A SpotBugs bad practice pattern, `HE_INHERITS_EQUALS_USE_HASHCODE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Override hashCode together with equals using the same fields, or make the class a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_INHERITS_EQUALS_USE_HASHCODE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-class-inherits-equals-and-uses-object-hashcode-he-inherits-equals-use-hashcode)

<a id="spotbugs-he-signature-declares-hashing-of-unhashable-class"></a>

### `spotbugs/HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS`

A SpotBugs correctness pattern, `HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Define hashCode in the key class, or change the signature to a type that defines it, before using it in a HashMap or HashSet.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_SIGNATURE_DECLARES_HASHING_OF_UNHASHABLE_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-signature-declares-use-of-unhashable-class-in-hashed-construct-he-signature-declares-hashing-of-unhashable-class)

<a id="spotbugs-he-use-of-unhashable-class"></a>

### `spotbugs/HE_USE_OF_UNHASHABLE_CLASS`

A SpotBugs correctness pattern, `HE_USE_OF_UNHASHABLE_CLASS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Define hashCode (and equals) in the class, or use IdentityHashMap if identity keys are wanted.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HE_USE_OF_UNHASHABLE_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#he-use-of-class-without-a-hashcode-method-in-a-hashed-data-structure-he-use-of-unhashable-class)

<a id="spotbugs-hrs-request-parameter-to-cookie"></a>

### `spotbugs/HRS_REQUEST_PARAMETER_TO_COOKIE`

A SpotBugs security pattern, `HRS_REQUEST_PARAMETER_TO_COOKIE`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Validate the request value against an allowlist or strict pattern before putting it in a Cookie.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HRS_REQUEST_PARAMETER_TO_COOKIE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#hrs-http-cookie-formed-from-untrusted-input-hrs-request-parameter-to-cookie)

<a id="spotbugs-hrs-request-parameter-to-http-header"></a>

### `spotbugs/HRS_REQUEST_PARAMETER_TO_HTTP_HEADER`

A SpotBugs security pattern, `HRS_REQUEST_PARAMETER_TO_HTTP_HEADER`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Validate the request value against an allowlist or strict pattern, rejecting CR and LF, before setting a header.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HRS_REQUEST_PARAMETER_TO_HTTP_HEADER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#hrs-http-response-splitting-vulnerability-hrs-request-parameter-to-http-header)

<a id="spotbugs-hsc-huge-shared-string-constant"></a>

### `spotbugs/HSC_HUGE_SHARED_STRING_CONSTANT`

A SpotBugs performance pattern, `HSC_HUGE_SHARED_STRING_CONSTANT`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Load the large text from a resource file at startup instead of embedding it as a string constant in the class.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HSC_HUGE_SHARED_STRING_CONSTANT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#hsc-huge-string-constants-is-duplicated-across-multiple-class-files-hsc-huge-shared-string-constant)

<a id="spotbugs-hsm-hiding-method"></a>

### `spotbugs/HSM_HIDING_METHOD`

A SpotBugs correctness pattern, `HSM_HIDING_METHOD`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the static method, or make it an instance method, so it no longer hides the superclass method.
- **Exception:** If this is intended, add `{"rule":"spotbugs/HSM_HIDING_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#hsm-method-hiding-should-be-avoided-hsm-hiding-method)

<a id="spotbugs-ia-ambiguous-invocation-of-inherited-or-outer-method"></a>

### `spotbugs/IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD`

A SpotBugs dodgy code pattern, `IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call super.run() for the inherited method or Outer.this.run() for the outer one; this.run() compiles to the same call and keeps the finding.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IA_AMBIGUOUS_INVOCATION_OF_INHERITED_OR_OUTER_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ia-potentially-ambiguous-invocation-of-either-an-inherited-or-outer-method-ia-ambiguous-invocation-of-inherited-or-outer-method)

<a id="spotbugs-ic-init-circularity"></a>

### `spotbugs/IC_INIT_CIRCULARITY`

A SpotBugs dodgy code pattern, `IC_INIT_CIRCULARITY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move the shared constants or setup into a class outside the cycle so its classes no longer initialize each other.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IC_INIT_CIRCULARITY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ic-initialization-circularity-ic-init-circularity)

<a id="spotbugs-ic-superclass-uses-subclass-during-initialization"></a>

### `spotbugs/IC_SUPERCLASS_USES_SUBCLASS_DURING_INITIALIZATION`

A SpotBugs bad practice pattern, `IC_SUPERCLASS_USES_SUBCLASS_DURING_INITIALIZATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move the subclass reference out of the superclass static initializer into a lazy holder class or a method.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IC_SUPERCLASS_USES_SUBCLASS_DURING_INITIALIZATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ic-superclass-uses-subclass-during-initialization-ic-superclass-uses-subclass-during-initialization)

<a id="spotbugs-icast-bad-shift-amount"></a>

### `spotbugs/ICAST_BAD_SHIFT_AMOUNT`

A SpotBugs correctness pattern, `ICAST_BAD_SHIFT_AMOUNT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Shift by an amount from 0 to 31 for int, or make the value a long, e.g. 1L \<\< n.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_BAD_SHIFT_AMOUNT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bshift-32-bit-int-shifted-by-an-amount-not-in-the-range-31-31-icast-bad-shift-amount)

<a id="spotbugs-icast-idiv-cast-to-double"></a>

### `spotbugs/ICAST_IDIV_CAST_TO_DOUBLE`

A SpotBugs dodgy code pattern, `ICAST_IDIV_CAST_TO_DOUBLE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Convert an operand before dividing, as in (double) a / b, so the division is not done in integers.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_IDIV_CAST_TO_DOUBLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#icast-integral-division-result-cast-to-double-or-float-icast-idiv-cast-to-double)

<a id="spotbugs-icast-int-2-long-as-instant"></a>

### `spotbugs/ICAST_INT_2_LONG_AS_INSTANT`

A SpotBugs correctness pattern, `ICAST_INT_2_LONG_AS_INSTANT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Convert to long before multiplying, e.g. Instant.ofEpochMilli(seconds \* 1000L), or use Instant.ofEpochSecond.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_INT_2_LONG_AS_INSTANT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#icast-int-value-converted-to-long-and-used-as-absolute-time-icast-int-2-long-as-instant)

<a id="spotbugs-icast-int-cast-to-double-passed-to-ceil"></a>

### `spotbugs/ICAST_INT_CAST_TO_DOUBLE_PASSED_TO_CEIL`

A SpotBugs correctness pattern, `ICAST_INT_CAST_TO_DOUBLE_PASSED_TO_CEIL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Divide as doubles, Math.ceil((double) a / b), or use Math.ceilDiv(a, b).
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_INT_CAST_TO_DOUBLE_PASSED_TO_CEIL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#icast-integral-value-cast-to-double-and-then-passed-to-math-ceil-icast-int-cast-to-double-passed-to-ceil)

<a id="spotbugs-icast-int-cast-to-float-passed-to-round"></a>

### `spotbugs/ICAST_INT_CAST_TO_FLOAT_PASSED_TO_ROUND`

A SpotBugs correctness pattern, `ICAST_INT_CAST_TO_FLOAT_PASSED_TO_ROUND`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Divide as floats or doubles before Math.round, e.g. Math.round((double) a / b); integer division already truncated.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_INT_CAST_TO_FLOAT_PASSED_TO_ROUND","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#icast-int-value-cast-to-float-and-then-passed-to-math-round-icast-int-cast-to-float-passed-to-round)

<a id="spotbugs-icast-integer-multiply-cast-to-long"></a>

### `spotbugs/ICAST_INTEGER_MULTIPLY_CAST_TO_LONG`

A SpotBugs dodgy code pattern, `ICAST_INTEGER_MULTIPLY_CAST_TO_LONG`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Widen an operand before multiplying, as in (long) a \* b, or use Math.multiplyExact.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_INTEGER_MULTIPLY_CAST_TO_LONG","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#icast-result-of-integer-multiplication-cast-to-long-icast-integer-multiply-cast-to-long)

<a id="spotbugs-icast-questionable-unsigned-right-shift"></a>

### `spotbugs/ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT`

A SpotBugs dodgy code pattern, `ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use >> when the cast keeps only bits the sign cannot reach, or keep an int with (x >>> n) & 0xFF instead of casting to byte or short.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#bshift-unsigned-right-shift-cast-to-short-byte-icast-questionable-unsigned-right-shift)

<a id="spotbugs-iil-elements-get-length-in-loop"></a>

### `spotbugs/IIL_ELEMENTS_GET_LENGTH_IN_LOOP`

A SpotBugs performance pattern, `IIL_ELEMENTS_GET_LENGTH_IN_LOOP`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Read nodes.getLength() once into a local int before the loop and use that local in the loop condition.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IIL_ELEMENTS_GET_LENGTH_IN_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iil-nodelist-getlength-called-in-a-loop-iil-elements-get-length-in-loop)

<a id="spotbugs-iil-pattern-compile-in-loop"></a>

### `spotbugs/IIL_PATTERN_COMPILE_IN_LOOP`

A SpotBugs performance pattern, `IIL_PATTERN_COMPILE_IN_LOOP`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compile the regex once into a private static final Pattern field and reuse it inside the loop.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IIL_PATTERN_COMPILE_IN_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iil-method-calls-pattern-compile-in-a-loop-iil-pattern-compile-in-loop)

<a id="spotbugs-iil-pattern-compile-in-loop-indirect"></a>

### `spotbugs/IIL_PATTERN_COMPILE_IN_LOOP_INDIRECT`

A SpotBugs performance pattern, `IIL_PATTERN_COMPILE_IN_LOOP_INDIRECT`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compile the regex once into a private static final Pattern field, and use that field in the method the loop calls.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IIL_PATTERN_COMPILE_IN_LOOP_INDIRECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iil-method-compiles-the-regular-expression-in-a-loop-iil-pattern-compile-in-loop-indirect)

<a id="spotbugs-iil-prepare-statement-in-loop"></a>

### `spotbugs/IIL_PREPARE_STATEMENT_IN_LOOP`

A SpotBugs performance pattern, `IIL_PREPARE_STATEMENT_IN_LOOP`.

- **Labels:** performance, persistence
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Prepare the statement once before the loop in try-with-resources, then set parameters and call addBatch inside the loop.
- **Fix:** With `nitpicker --fix --rule spotbugs/IIL_PREPARE_STATEMENT_IN_LOOP`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IIL_PREPARE_STATEMENT_IN_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iil-method-calls-preparestatement-in-a-loop-iil-prepare-statement-in-loop)

<a id="spotbugs-iio-inefficient-index-of"></a>

### `spotbugs/IIO_INEFFICIENT_INDEX_OF`

A SpotBugs performance pattern, `IIO_INEFFICIENT_INDEX_OF`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a char to indexOf (s.indexOf('x')) instead of a one-character String.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IIO_INEFFICIENT_INDEX_OF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iio-inefficient-use-of-string-indexof-string-iio-inefficient-index-of)

<a id="spotbugs-iio-inefficient-last-index-of"></a>

### `spotbugs/IIO_INEFFICIENT_LAST_INDEX_OF`

A SpotBugs performance pattern, `IIO_INEFFICIENT_LAST_INDEX_OF`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a char to lastIndexOf (s.lastIndexOf('x')) instead of a one-character String.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IIO_INEFFICIENT_LAST_INDEX_OF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iio-inefficient-use-of-string-lastindexof-string-iio-inefficient-last-index-of)

<a id="spotbugs-iju-assert-method-invoked-from-run-method"></a>

### `spotbugs/IJU_ASSERT_METHOD_INVOKED_FROM_RUN_METHOD`

A SpotBugs correctness pattern, `IJU_ASSERT_METHOD_INVOKED_FROM_RUN_METHOD`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Do not assert inside a run method; capture the result or exception and assert it on the test thread after join.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IJU_ASSERT_METHOD_INVOKED_FROM_RUN_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iju-junit-assertion-in-run-method-will-not-be-noticed-by-junit-iju-assert-method-invoked-from-run-method)

<a id="spotbugs-iju-bad-suite-method"></a>

### `spotbugs/IJU_BAD_SUITE_METHOD`

A SpotBugs correctness pattern, `IJU_BAD_SUITE_METHOD`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the JUnit 3 suite method with JUnit 5 @Test methods; use @Suite or @Nested for grouping.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IJU_BAD_SUITE_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iju-testcase-declares-a-bad-suite-method-iju-bad-suite-method)

<a id="spotbugs-iju-no-tests"></a>

### `spotbugs/IJU_NO_TESTS`

A SpotBugs correctness pattern, `IJU_NO_TESTS`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Stop extending TestCase: write JUnit 5 @Test methods in a plain class, or delete the class.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IJU_NO_TESTS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iju-testcase-has-no-tests-iju-no-tests)

<a id="spotbugs-iju-setup-no-super"></a>

### `spotbugs/IJU_SETUP_NO_SUPER`

A SpotBugs correctness pattern, `IJU_SETUP_NO_SUPER`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move to JUnit 5 and use @BeforeEach with no inheritance; if staying on TestCase, call super.setUp().
- **Exception:** If this is intended, add `{"rule":"spotbugs/IJU_SETUP_NO_SUPER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iju-testcase-defines-setup-that-doesn-t-call-super-setup-iju-setup-no-super)

<a id="spotbugs-iju-suite-not-static"></a>

### `spotbugs/IJU_SUITE_NOT_STATIC`

A SpotBugs correctness pattern, `IJU_SUITE_NOT_STATIC`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the JUnit 3 suite method with JUnit 5 @Test methods; if staying on TestCase, make suite() public static.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IJU_SUITE_NOT_STATIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iju-testcase-implements-a-non-static-suite-method-iju-suite-not-static)

<a id="spotbugs-iju-teardown-no-super"></a>

### `spotbugs/IJU_TEARDOWN_NO_SUPER`

A SpotBugs correctness pattern, `IJU_TEARDOWN_NO_SUPER`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move to JUnit 5 and use @AfterEach with no inheritance; if staying on TestCase, call super.tearDown().
- **Exception:** If this is intended, add `{"rule":"spotbugs/IJU_TEARDOWN_NO_SUPER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#iju-testcase-defines-teardown-that-doesn-t-call-super-teardown-iju-teardown-no-super)

<a id="spotbugs-il-container-added-to-itself"></a>

### `spotbugs/IL_CONTAINER_ADDED_TO_ITSELF`

A SpotBugs correctness pattern, `IL_CONTAINER_ADDED_TO_ITSELF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add a different collection or element; a collection added to itself breaks hashCode and toString.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IL_CONTAINER_ADDED_TO_ITSELF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#il-a-collection-is-added-to-itself-il-container-added-to-itself)

<a id="spotbugs-il-infinite-loop"></a>

### `spotbugs/IL_INFINITE_LOOP`

A SpotBugs correctness pattern, `IL_INFINITE_LOOP`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the loop condition depend on a variable the body changes, or add a break or return that ends it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IL_INFINITE_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#il-an-apparent-infinite-loop-il-infinite-loop)

<a id="spotbugs-il-infinite-recursive-loop"></a>

### `spotbugs/IL_INFINITE_RECURSIVE_LOOP`

A SpotBugs correctness pattern, `IL_INFINITE_RECURSIVE_LOOP`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the method a base case, or call a different method; it currently calls itself with no way to stop.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IL_INFINITE_RECURSIVE_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#il-an-apparent-infinite-recursive-loop-il-infinite-recursive-loop)

<a id="spotbugs-im-average-computation-could-overflow"></a>

### `spotbugs/IM_AVERAGE_COMPUTATION_COULD_OVERFLOW`

A SpotBugs dodgy code pattern, `IM_AVERAGE_COMPUTATION_COULD_OVERFLOW`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compute the midpoint as (low + high) >>> 1, or low + (high - low) / 2.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IM_AVERAGE_COMPUTATION_COULD_OVERFLOW","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#im-computation-of-average-could-overflow-im-average-computation-could-overflow)

<a id="spotbugs-im-bad-check-for-odd"></a>

### `spotbugs/IM_BAD_CHECK_FOR_ODD`

A SpotBugs dodgy code pattern, `IM_BAD_CHECK_FOR_ODD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test oddness with x % 2 != 0, because x % 2 == 1 is false for negative odd numbers.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IM_BAD_CHECK_FOR_ODD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#im-check-for-oddness-that-won-t-work-for-negative-numbers-im-bad-check-for-odd)

<a id="spotbugs-im-multiplying-result-of-irem"></a>

### `spotbugs/IM_MULTIPLYING_RESULT_OF_IREM`

A SpotBugs correctness pattern, `IM_MULTIPLYING_RESULT_OF_IREM`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add parentheses to show the intent: (i % 60) \* 1000 or i % (60 \* 1000).
- **Exception:** If this is intended, add `{"rule":"spotbugs/IM_MULTIPLYING_RESULT_OF_IREM","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#im-integer-multiply-of-result-of-integer-remainder-im-multiplying-result-of-irem)

<a id="spotbugs-ima-inefficient-member-access"></a>

### `spotbugs/IMA_INEFFICIENT_MEMBER_ACCESS`

A SpotBugs performance pattern, `IMA_INEFFICIENT_MEMBER_ACCESS`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Keep the member private; since Java 11 nested classes reach private members directly, without the accessor this rule measures.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IMA_INEFFICIENT_MEMBER_ACCESS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ima-method-accesses-a-private-member-variable-of-owning-class-ima-inefficient-member-access)

<a id="spotbugs-imse-dont-catch-imse"></a>

### `spotbugs/IMSE_DONT_CATCH_IMSE`

A SpotBugs bad practice pattern, `IMSE_DONT_CATCH_IMSE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the code so no IllegalMonitorStateException occurs: call wait, notify and unlock only while holding the monitor or lock.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IMSE_DONT_CATCH_IMSE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#imse-dubious-catching-of-illegalmonitorstateexception-imse-dont-catch-imse)

<a id="spotbugs-int-bad-comparison-with-int-value"></a>

### `spotbugs/INT_BAD_COMPARISON_WITH_INT_VALUE`

A SpotBugs correctness pattern, `INT_BAD_COMPARISON_WITH_INT_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the constant to a value in int range, or declare the variable long if it must hold values that large.
- **Exception:** If this is intended, add `{"rule":"spotbugs/INT_BAD_COMPARISON_WITH_INT_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#int-bad-comparison-of-int-value-with-long-constant-int-bad-comparison-with-int-value)

<a id="spotbugs-int-bad-comparison-with-nonnegative-value"></a>

### `spotbugs/INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE`

A SpotBugs correctness pattern, `INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the comparison; a value that cannot be negative never satisfies it, or fix which value is tested.
- **Exception:** If this is intended, add `{"rule":"spotbugs/INT_BAD_COMPARISON_WITH_NONNEGATIVE_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#int-bad-comparison-of-nonnegative-value-with-negative-constant-or-zero-int-bad-comparison-with-nonnegative-value)

<a id="spotbugs-int-bad-comparison-with-signed-byte"></a>

### `spotbugs/INT_BAD_COMPARISON_WITH_SIGNED_BYTE`

A SpotBugs correctness pattern, `INT_BAD_COMPARISON_WITH_SIGNED_BYTE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Mask the byte first: (b & 0xFF) == 0x80, since a signed byte is never above 127.
- **Exception:** If this is intended, add `{"rule":"spotbugs/INT_BAD_COMPARISON_WITH_SIGNED_BYTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#int-bad-comparison-of-signed-byte-int-bad-comparison-with-signed-byte)

<a id="spotbugs-int-bad-rem-by-1"></a>

### `spotbugs/INT_BAD_REM_BY_1`

A SpotBugs dodgy code pattern, `INT_BAD_REM_BY_1`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the % 1 operation, which is always 0, or use the divisor that was intended.
- **Exception:** If this is intended, add `{"rule":"spotbugs/INT_BAD_REM_BY_1","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#int-integer-remainder-modulo-1-int-bad-rem-by-1)

<a id="spotbugs-int-vacuous-bit-operation"></a>

### `spotbugs/INT_VACUOUS_BIT_OPERATION`

A SpotBugs dodgy code pattern, `INT_VACUOUS_BIT_OPERATION`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the bit operation that never changes the value, or correct the mask or operand.
- **Exception:** If this is intended, add `{"rule":"spotbugs/INT_VACUOUS_BIT_OPERATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#int-vacuous-bit-mask-operation-on-integer-value-int-vacuous-bit-operation)

<a id="spotbugs-int-vacuous-comparison"></a>

### `spotbugs/INT_VACUOUS_COMPARISON`

A SpotBugs dodgy code pattern, `INT_VACUOUS_COMPARISON`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the comparison that the value's range makes always true or false, or compare the right operand.
- **Exception:** If this is intended, add `{"rule":"spotbugs/INT_VACUOUS_COMPARISON","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#int-vacuous-comparison-of-integer-value-int-vacuous-comparison)

<a id="spotbugs-io-appending-to-object-output-stream"></a>

### `spotbugs/IO_APPENDING_TO_OBJECT_OUTPUT_STREAM`

A SpotBugs correctness pattern, `IO_APPENDING_TO_OBJECT_OUTPUT_STREAM`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write a new file for each ObjectOutputStream, or keep one stream open for all writes; appending corrupts the stream header.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IO_APPENDING_TO_OBJECT_OUTPUT_STREAM","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#io-doomed-attempt-to-append-to-an-object-output-stream-io-appending-to-object-output-stream)

<a id="spotbugs-ip-parameter-is-dead-but-overwritten"></a>

### `spotbugs/IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN`

A SpotBugs correctness pattern, `IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the parameter's value before assigning it, or remove the parameter and use a local.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IP_PARAMETER_IS_DEAD_BUT_OVERWRITTEN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ip-a-parameter-is-dead-upon-entry-to-a-method-but-overwritten-ip-parameter-is-dead-but-overwritten)

<a id="spotbugs-is-field-not-guarded"></a>

### `spotbugs/IS_FIELD_NOT_GUARDED`

A SpotBugs multithreaded correctness pattern, `IS_FIELD_NOT_GUARDED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Hold the lock named in the @GuardedBy annotation around every access to the field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IS_FIELD_NOT_GUARDED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#is-field-not-guarded-against-concurrent-access-is-field-not-guarded)

<a id="spotbugs-is-inconsistent-sync"></a>

### `spotbugs/IS_INCONSISTENT_SYNC`

A SpotBugs multithreaded correctness pattern, `IS_INCONSISTENT_SYNC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard every read and write of the field with the same lock, or make it final, volatile or an atomic type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IS_INCONSISTENT_SYNC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#is-inconsistent-synchronization-is-inconsistent-sync)

<a id="spotbugs-is2-inconsistent-sync"></a>

### `spotbugs/IS2_INCONSISTENT_SYNC`

A SpotBugs multithreaded correctness pattern, `IS2_INCONSISTENT_SYNC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard every read and write of the field with the same lock, or make it final, volatile or an atomic type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IS2_INCONSISTENT_SYNC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#is-inconsistent-synchronization-is2-inconsistent-sync)

<a id="spotbugs-isc-instantiate-static-class"></a>

### `spotbugs/ISC_INSTANTIATE_STATIC_CLASS`

A SpotBugs bad practice pattern, `ISC_INSTANTIATE_STATIC_CLASS`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call the static methods on the class name, for example Util.parse(x), instead of creating an instance.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ISC_INSTANTIATE_STATIC_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#isc-needless-instantiation-of-class-that-only-supplies-static-methods-isc-instantiate-static-class)

<a id="spotbugs-it-no-such-element"></a>

### `spotbugs/IT_NO_SUCH_ELEMENT`

A SpotBugs bad practice pattern, `IT_NO_SUCH_ELEMENT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Throw NoSuchElementException from next() when hasNext() would be false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/IT_NO_SUCH_ELEMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#it-iterator-next-method-cannot-throw-nosuchelementexception-it-no-such-element)

<a id="spotbugs-ita-inefficient-to-array"></a>

### `spotbugs/ITA_INEFFICIENT_TO_ARRAY`

A SpotBugs performance pattern, `ITA_INEFFICIENT_TO_ARRAY`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass the array constructor, list.toArray(String[]::new); toArray(new String[0]) is the form this rule flags.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ITA_INEFFICIENT_TO_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ita-method-uses-toarray-with-zero-length-array-argument-ita-inefficient-to-array)

<a id="spotbugs-j2ee-store-of-non-serializable-object-into-session"></a>

### `spotbugs/J2EE_STORE_OF_NON_SERIALIZABLE_OBJECT_INTO_SESSION`

A SpotBugs bad practice pattern, `J2EE_STORE_OF_NON_SERIALIZABLE_OBJECT_INTO_SESSION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store only Serializable values, such as records of strings and numbers, in the HttpSession.
- **Exception:** If this is intended, add `{"rule":"spotbugs/J2EE_STORE_OF_NON_SERIALIZABLE_OBJECT_INTO_SESSION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#j2ee-store-of-non-serializable-object-into-httpsession-j2ee-store-of-non-serializable-object-into-session)

<a id="spotbugs-jcip-field-isnt-final-in-immutable-class"></a>

### `spotbugs/JCIP_FIELD_ISNT_FINAL_IN_IMMUTABLE_CLASS`

A SpotBugs bad practice pattern, `JCIP_FIELD_ISNT_FINAL_IN_IMMUTABLE_CLASS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare every field of the @Immutable class final, or make the class a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/JCIP_FIELD_ISNT_FINAL_IN_IMMUTABLE_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#jcip-fields-of-immutable-classes-should-be-final-jcip-field-isnt-final-in-immutable-class)

<a id="spotbugs-jlm-jsr166-lock-monitorenter"></a>

### `spotbugs/JLM_JSR166_LOCK_MONITORENTER`

A SpotBugs multithreaded correctness pattern, `JLM_JSR166_LOCK_MONITORENTER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call lock.lock() and unlock() in try/finally instead of using synchronized on a Lock object.
- **Exception:** If this is intended, add `{"rule":"spotbugs/JLM_JSR166_LOCK_MONITORENTER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#jlm-synchronization-performed-on-lock-jlm-jsr166-lock-monitorenter)

<a id="spotbugs-jlm-jsr166-utilconcurrent-monitorenter"></a>

### `spotbugs/JLM_JSR166_UTILCONCURRENT_MONITORENTER`

A SpotBugs multithreaded correctness pattern, `JLM_JSR166_UTILCONCURRENT_MONITORENTER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the concurrent class's own atomic methods, or a separate private lock Object, instead of synchronized on it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/JLM_JSR166_UTILCONCURRENT_MONITORENTER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#jlm-synchronization-performed-on-util-concurrent-instance-jlm-jsr166-utilconcurrent-monitorenter)

<a id="spotbugs-jml-jsr166-calling-wait-rather-than-await"></a>

### `spotbugs/JML_JSR166_CALLING_WAIT_RATHER_THAN_AWAIT`

A SpotBugs multithreaded correctness pattern, `JML_JSR166_CALLING_WAIT_RATHER_THAN_AWAIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call await(), signal() and signalAll() on the Condition instead of wait(), notify() and notifyAll().
- **Exception:** If this is intended, add `{"rule":"spotbugs/JML_JSR166_CALLING_WAIT_RATHER_THAN_AWAIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#jlm-using-monitor-style-wait-methods-on-util-concurrent-abstraction-jml-jsr166-calling-wait-rather-than-await)

<a id="spotbugs-jua-dont-assert-instanceof-in-tests"></a>

### `spotbugs/JUA_DONT_ASSERT_INSTANCEOF_IN_TESTS`

A SpotBugs bad practice pattern, `JUA_DONT_ASSERT_INSTANCEOF_IN_TESTS`.

- **Labels:** tests
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write assertInstanceOf(Foo.class, value), which fails with the actual type and returns the cast value, instead of assertTrue(value instanceof Foo).
- **Exception:** If this is intended, add `{"rule":"spotbugs/JUA_DONT_ASSERT_INSTANCEOF_IN_TESTS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#jua-asserting-value-of-instanceof-in-tests-is-not-recommended-jua-dont-assert-instanceof-in-tests)

<a id="spotbugs-lg-lost-logger-due-to-weak-reference"></a>

### `spotbugs/LG_LOST_LOGGER_DUE_TO_WEAK_REFERENCE`

A SpotBugs experimental pattern, `LG_LOST_LOGGER_DUE_TO_WEAK_REFERENCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Hold the Logger in a private static final field, so it is not garbage collected with its configuration.
- **Exception:** If this is intended, add `{"rule":"spotbugs/LG_LOST_LOGGER_DUE_TO_WEAK_REFERENCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#lg-potential-lost-logger-changes-due-to-weak-reference-in-openjdk-lg-lost-logger-due-to-weak-reference)

<a id="spotbugs-li-lazy-init-static"></a>

### `spotbugs/LI_LAZY_INIT_STATIC`

A SpotBugs multithreaded correctness pattern, `LI_LAZY_INIT_STATIC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Initialize the static field eagerly as static final, or use a holder class, instead of unsynchronized lazy init.
- **Exception:** If this is intended, add `{"rule":"spotbugs/LI_LAZY_INIT_STATIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#li-incorrect-lazy-initialization-of-static-field-li-lazy-init-static)

<a id="spotbugs-li-lazy-init-update-static"></a>

### `spotbugs/LI_LAZY_INIT_UPDATE_STATIC`

A SpotBugs multithreaded correctness pattern, `LI_LAZY_INIT_UPDATE_STATIC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Build the object completely in a local, then assign the static field once; or initialize it eagerly as static final.
- **Exception:** If this is intended, add `{"rule":"spotbugs/LI_LAZY_INIT_UPDATE_STATIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#li-incorrect-lazy-initialization-and-update-of-static-field-li-lazy-init-update-static)
