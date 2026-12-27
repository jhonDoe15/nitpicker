# Java and Kotlin: SpotBugs rules M to Z

The SpotBugs bug patterns from M to Z that the Java and Kotlin presets run on compiled classes: Java with Gradle or Maven, Kotlin with Gradle. This page lists 272 rules. [All pages](README.md).

The guide for these rules: [docs/java-preset.md](../java-preset.md).

SpotBugs 4.9.8 is under the LGPL-2.1, so this page names each rule and its category only; the description is in the documentation each entry links to.

In the Java preset, an entry of `exceptions` names a finding as it prints, `<tool>/<rule>` with one of the tools `pmd`, `spotbugs`, `errorprone`, `archunit`, `effects`, `google-java-format`, `palantir-java-format`, `jacoco`, `checkstyle`, `crap`, `duplicates`, `pit`, `structure`, `coupling`, `javac`, `forbiddenapis`, `dependencies`, `spring` and `test-runtime`, or one of these rules: `function-lines-limit`, `function-statements-limit`, `function-control-nesting-limit`, `function-parameters-limit`, `function-complexity-limit`, `crap-score-limit`, `crap-coverage-unknown`, `changed-branch-coverage`, `mutant-survived`, `mutant-nocoverage`, `duplicate-clone`, `stability-direction`, `package-cycle`, `no-production-runtime`, `file-lines-limit`, `line-length-limit`, `folder-files-limit`, `slow-test`, `committed-env-file`, `committed-private-key`, `committed-binary`, `large-file`, `committed-build-output`, `committed-minified-bundle`, `migration-order`, `migration-hardcoded-name`, `migration-changed`, `migration-not-null`, `test-asserts-a-mock`, `start-schema-push`, `foreign-key-index`, `field-limit-mismatch`, `musl-default-allocator`, `lint-check-suppressed-everywhere`, `pmd-xpath-rule-mistake`, `only-end-to-end-covered`, `new-member-hits-default`, `co-change`, `duplicate-definition`, `exported-name-collision`, `sibling-copy-edit`, `near-duplicate`, `decided-condition`, `duplicate-branch`, `result-slip`, `integer-slip`, `shorter-condition`, `shared-used-by-one-feature`, `feature-internal-import`, `shared-imports-feature`, `feature-cycle`, `foreign-feature-persistence`, `test-only-export`, `doc-comment-content`, `test-console-output`, `mutable-state-escape`, `context-threading`, `caller-protocol`, `protocol-contract`, `forwarding-chain`, `disjoint-consumer-groups`, `data-clump`, `repeated-policy-decision`, `foreign-state-decision`, `shallow-module`, `refused-member`, `pass-through-module`, `repeated-format`, `restated-list`, `second-library`, `repeated-condition`, `conflicting-default`, `library-copy`, `repeated-conversion`, `repeated-block`, `unread-setting`, `folder-depth-limit`, `class-methods-limit`, `class-fields-limit` and `inheritance-depth-limit`. The Kotlin preset takes the same `<tool>/<rule>` form for the Java sources of a mixed module.

Unless an entry says otherwise:

- **Presets:** Java and Kotlin
- **Analyzers:** `java` (Java); `kotlin` (Kotlin)
- **Builds:** Gradle and Maven
- **Fix:** None: fix it by hand.

<a id="spotbugs-mc-overridable-method-call-in-clone"></a>

### `spotbugs/MC_OVERRIDABLE_METHOD_CALL_IN_CLONE`

A SpotBugs malicious code vulnerability pattern, `MC_OVERRIDABLE_METHOD_CALL_IN_CLONE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call only private, static or final methods from clone, or replace clone with a copy constructor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MC_OVERRIDABLE_METHOD_CALL_IN_CLONE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mc-an-overridable-method-is-called-from-the-clone-method-mc-overridable-method-call-in-clone)

<a id="spotbugs-mc-overridable-method-call-in-constructor"></a>

### `spotbugs/MC_OVERRIDABLE_METHOD_CALL_IN_CONSTRUCTOR`

A SpotBugs malicious code vulnerability pattern, `MC_OVERRIDABLE_METHOD_CALL_IN_CONSTRUCTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call only private, static or final methods from the constructor, or make the class final.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MC_OVERRIDABLE_METHOD_CALL_IN_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mc-an-overridable-method-is-called-from-a-constructor-mc-overridable-method-call-in-constructor)

<a id="spotbugs-mc-overridable-method-call-in-read-object"></a>

### `spotbugs/MC_OVERRIDABLE_METHOD_CALL_IN_READ_OBJECT`

A SpotBugs malicious code vulnerability pattern, `MC_OVERRIDABLE_METHOD_CALL_IN_READ_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call only private, static or final methods from readObject, or make the class final.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MC_OVERRIDABLE_METHOD_CALL_IN_READ_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mc-an-overridable-method-is-called-from-the-readobject-method-mc-overridable-method-call-in-read-object)

<a id="spotbugs-me-enum-field-setter"></a>

### `spotbugs/ME_ENUM_FIELD_SETTER`

A SpotBugs bad practice pattern, `ME_ENUM_FIELD_SETTER`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the public setter and give the enum final fields set in its constructor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ME_ENUM_FIELD_SETTER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#me-public-enum-method-unconditionally-sets-its-field-me-enum-field-setter)

<a id="spotbugs-me-mutable-enum-field"></a>

### `spotbugs/ME_MUTABLE_ENUM_FIELD`

A SpotBugs bad practice pattern, `ME_MUTABLE_ENUM_FIELD`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the enum field final and use an immutable type such as List.of(...) instead of a mutable one.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ME_MUTABLE_ENUM_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#me-enum-field-is-public-and-mutable-me-mutable-enum-field)

<a id="spotbugs-mf-class-masks-field"></a>

### `spotbugs/MF_CLASS_MASKS_FIELD`

A SpotBugs correctness pattern, `MF_CLASS_MASKS_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the subclass field, or remove it and use the inherited one; the duplicate name hides the superclass field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MF_CLASS_MASKS_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mf-class-defines-field-that-masks-a-superclass-field-mf-class-masks-field)

<a id="spotbugs-mf-method-masks-field"></a>

### `spotbugs/MF_METHOD_MASKS_FIELD`

A SpotBugs correctness pattern, `MF_METHOD_MASKS_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the local variable so it does not shadow the field, or assign this.field when the field is meant.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MF_METHOD_MASKS_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mf-method-defines-a-variable-that-obscures-a-field-mf-method-masks-field)

<a id="spotbugs-ml-sync-on-field-to-guard-changing-that-field"></a>

### `spotbugs/ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD`

A SpotBugs multithreaded correctness pattern, `ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a separate private final Object lock, not on the field being reassigned.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ML_SYNC_ON_FIELD_TO_GUARD_CHANGING_THAT_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ml-synchronization-on-field-in-futile-attempt-to-guard-that-field-ml-sync-on-field-to-guard-changing-that-field)

<a id="spotbugs-ml-sync-on-updated-field"></a>

### `spotbugs/ML_SYNC_ON_UPDATED_FIELD`

A SpotBugs multithreaded correctness pattern, `ML_SYNC_ON_UPDATED_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on a separate private final Object lock, not on a field whose value is changed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ML_SYNC_ON_UPDATED_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ml-method-synchronizes-on-an-updated-field-ml-sync-on-updated-field)

<a id="spotbugs-ms-cannot-be-final"></a>

### `spotbugs/MS_CANNOT_BE_FINAL`

A SpotBugs malicious code vulnerability pattern, `MS_CANNOT_BE_FINAL`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the static field private and change it only through methods of its own class, or move the state into an instance field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_CANNOT_BE_FINAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-isn-t-final-and-cannot-be-protected-from-malicious-code-ms-cannot-be-final)

<a id="spotbugs-ms-expose-buf"></a>

### `spotbugs/MS_EXPOSE_BUF`

A SpotBugs malicious code vulnerability pattern, `MS_EXPOSE_BUF`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Expose a read-only view with buf.asReadOnlyBuffer() instead of the shared static buffer.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_EXPOSE_BUF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-may-expose-internal-representation-by-returning-a-buffer-sharing-non-public-data-ms-expose-buf)

<a id="spotbugs-ms-expose-rep"></a>

### `spotbugs/MS_EXPOSE_REP`

A SpotBugs malicious code vulnerability pattern, `MS_EXPOSE_REP`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return a copy from the static accessor, such as array.clone() or List.copyOf(items); a deliberately shared singleton instance is the exception case.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_EXPOSE_REP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-public-static-method-may-expose-internal-representation-by-returning-a-mutable-object-or-array-ms-expose-rep)

<a id="spotbugs-ms-final-pkgprotect"></a>

### `spotbugs/MS_FINAL_PKGPROTECT`

A SpotBugs malicious code vulnerability pattern, `MS_FINAL_PKGPROTECT`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the field private and final, or hold an immutable value (List.of, a record) so protection is unnecessary.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_FINAL_PKGPROTECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-should-be-both-final-and-package-protected-ms-final-pkgprotect)

<a id="spotbugs-ms-mutable-array"></a>

### `spotbugs/MS_MUTABLE_ARRAY`

A SpotBugs malicious code vulnerability pattern, `MS_MUTABLE_ARRAY`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the array private and return a clone from a method, or expose an immutable List.of(...) instead.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_MUTABLE_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-is-a-mutable-array-ms-mutable-array)

<a id="spotbugs-ms-mutable-collection"></a>

### `spotbugs/MS_MUTABLE_COLLECTION`

A SpotBugs malicious code vulnerability pattern, `MS_MUTABLE_COLLECTION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the field as List.of(...), Set.of(...) or Map.of(...) so the collection is immutable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_MUTABLE_COLLECTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-is-a-mutable-collection-ms-mutable-collection)

<a id="spotbugs-ms-mutable-collection-pkgprotect"></a>

### `spotbugs/MS_MUTABLE_COLLECTION_PKGPROTECT`

A SpotBugs malicious code vulnerability pattern, `MS_MUTABLE_COLLECTION_PKGPROTECT`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the field as List.of(...), Set.of(...) or Map.of(...) so the collection is immutable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_MUTABLE_COLLECTION_PKGPROTECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-is-a-mutable-collection-which-should-be-package-protected-ms-mutable-collection-pkgprotect)

<a id="spotbugs-ms-mutable-hashtable"></a>

### `spotbugs/MS_MUTABLE_HASHTABLE`

A SpotBugs malicious code vulnerability pattern, `MS_MUTABLE_HASHTABLE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the field as Map.of(...) or Map.copyOf(m) so the table is immutable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_MUTABLE_HASHTABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-is-a-mutable-hashtable-ms-mutable-hashtable)

<a id="spotbugs-ms-ooi-pkgprotect"></a>

### `spotbugs/MS_OOI_PKGPROTECT`

A SpotBugs malicious code vulnerability pattern, `MS_OOI_PKGPROTECT`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the interface's array or mutable collection constant with List.of(...) or Map.of(...), or move it into a class as a private field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_OOI_PKGPROTECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-should-be-moved-out-of-an-interface-and-made-package-protected-ms-ooi-pkgprotect)

<a id="spotbugs-ms-pkgprotect"></a>

### `spotbugs/MS_PKGPROTECT`

A SpotBugs malicious code vulnerability pattern, `MS_PKGPROTECT`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the static field private and add an accessor that returns a copy, or hold an immutable value such as List.of(...).
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_PKGPROTECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-should-be-package-protected-ms-pkgprotect)

<a id="spotbugs-ms-should-be-final"></a>

### `spotbugs/MS_SHOULD_BE_FINAL`

A SpotBugs malicious code vulnerability pattern, `MS_SHOULD_BE_FINAL`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add final to the static field and assign it once at declaration.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_SHOULD_BE_FINAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-isn-t-final-but-should-be-ms-should-be-final)

<a id="spotbugs-ms-should-be-refactored-to-be-final"></a>

### `spotbugs/MS_SHOULD_BE_REFACTORED_TO_BE_FINAL`

A SpotBugs malicious code vulnerability pattern, `MS_SHOULD_BE_REFACTORED_TO_BE_FINAL`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the static field once in a static initializer and declare it final.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MS_SHOULD_BE_REFACTORED_TO_BE_FINAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ms-field-isn-t-final-but-should-be-refactored-to-be-so-ms-should-be-refactored-to-be-final)

<a id="spotbugs-msf-mutable-servlet-field"></a>

### `spotbugs/MSF_MUTABLE_SERVLET_FIELD`

A SpotBugs multithreaded correctness pattern, `MSF_MUTABLE_SERVLET_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Keep request state in local variables, or make the servlet field final and immutable; servlet instances are shared by threads.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MSF_MUTABLE_SERVLET_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#msf-mutable-servlet-field-msf-mutable-servlet-field)

<a id="spotbugs-mtia-suspect-servlet-instance-field"></a>

### `spotbugs/MTIA_SUSPECT_SERVLET_INSTANCE_FIELD`

A SpotBugs dodgy code pattern, `MTIA_SUSPECT_SERVLET_INSTANCE_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move the instance field into doGet or doPost as a local variable; servlet instances are shared by all request threads.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MTIA_SUSPECT_SERVLET_INSTANCE_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mtia-class-extends-servlet-class-and-uses-instance-variables-mtia-suspect-servlet-instance-field)

<a id="spotbugs-mtia-suspect-struts-instance-field"></a>

### `spotbugs/MTIA_SUSPECT_STRUTS_INSTANCE_FIELD`

A SpotBugs dodgy code pattern, `MTIA_SUSPECT_STRUTS_INSTANCE_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the instance field from the Action and keep that state in locals or the form bean; Actions are shared across requests.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MTIA_SUSPECT_STRUTS_INSTANCE_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mtia-class-extends-struts-action-class-and-uses-instance-variables-mtia-suspect-struts-instance-field)

<a id="spotbugs-mwn-mismatched-notify"></a>

### `spotbugs/MWN_MISMATCHED_NOTIFY`

A SpotBugs multithreaded correctness pattern, `MWN_MISMATCHED_NOTIFY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call notify or notifyAll on the same object whose synchronized block you are in.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MWN_MISMATCHED_NOTIFY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mwn-mismatched-notify-mwn-mismatched-notify)

<a id="spotbugs-mwn-mismatched-wait"></a>

### `spotbugs/MWN_MISMATCHED_WAIT`

A SpotBugs multithreaded correctness pattern, `MWN_MISMATCHED_WAIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call wait on the same object whose synchronized block you are in, inside a while loop.
- **Exception:** If this is intended, add `{"rule":"spotbugs/MWN_MISMATCHED_WAIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#mwn-mismatched-wait-mwn-mismatched-wait)

<a id="spotbugs-nm-bad-equal"></a>

### `spotbugs/NM_BAD_EQUAL`

A SpotBugs correctness pattern, `NM_BAD_EQUAL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename equal(Object) to equals(Object) and add @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_BAD_EQUAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-defines-equal-object-should-it-be-equals-object-nm-bad-equal)

<a id="spotbugs-nm-class-naming-convention"></a>

### `spotbugs/NM_CLASS_NAMING_CONVENTION`

A SpotBugs bad practice pattern, `NM_CLASS_NAMING_CONVENTION`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Name the class in UpperCamelCase, such as OrderService.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_CLASS_NAMING_CONVENTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-names-should-start-with-an-upper-case-letter-nm-class-naming-convention)

<a id="spotbugs-nm-class-not-exception"></a>

### `spotbugs/NM_CLASS_NOT_EXCEPTION`

A SpotBugs bad practice pattern, `NM_CLASS_NOT_EXCEPTION`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the class so it does not end in Exception, or make it extend Exception or RuntimeException.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_CLASS_NOT_EXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-is-not-derived-from-an-exception-even-though-it-is-named-as-such-nm-class-not-exception)

<a id="spotbugs-nm-confusing"></a>

### `spotbugs/NM_CONFUSING`

A SpotBugs bad practice pattern, `NM_CONFUSING`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename one of the two methods so they differ by more than letter case.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_CONFUSING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-confusing-method-names-nm-confusing)

<a id="spotbugs-nm-field-naming-convention"></a>

### `spotbugs/NM_FIELD_NAMING_CONVENTION`

A SpotBugs bad practice pattern, `NM_FIELD_NAMING_CONVENTION`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Name fields in lowerCamelCase, and static final constants in UPPER_SNAKE_CASE.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_FIELD_NAMING_CONVENTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-non-final-field-names-should-start-with-a-lower-case-letter-final-fields-should-be-uppercase-with-words-separated-by-underscores-nm-field-naming-convention)

<a id="spotbugs-nm-future-keyword-used-as-identifier"></a>

### `spotbugs/NM_FUTURE_KEYWORD_USED_AS_IDENTIFIER`

A SpotBugs bad practice pattern, `NM_FUTURE_KEYWORD_USED_AS_IDENTIFIER`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the identifier, since it is a reserved word in newer Java versions (assert, enum, var, record, yield).
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_FUTURE_KEYWORD_USED_AS_IDENTIFIER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-use-of-identifier-that-is-a-keyword-in-later-versions-of-java-nm-future-keyword-used-as-identifier)

<a id="spotbugs-nm-future-keyword-used-as-member-identifier"></a>

### `spotbugs/NM_FUTURE_KEYWORD_USED_AS_MEMBER_IDENTIFIER`

A SpotBugs bad practice pattern, `NM_FUTURE_KEYWORD_USED_AS_MEMBER_IDENTIFIER`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the member, since its name is a reserved word in newer Java versions (assert, enum, var, record, yield).
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_FUTURE_KEYWORD_USED_AS_MEMBER_IDENTIFIER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-use-of-identifier-that-is-a-keyword-in-later-versions-of-java-nm-future-keyword-used-as-member-identifier)

<a id="spotbugs-nm-lcase-hashcode"></a>

### `spotbugs/NM_LCASE_HASHCODE`

A SpotBugs correctness pattern, `NM_LCASE_HASHCODE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename hashcode() to hashCode() and add @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_LCASE_HASHCODE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-defines-hashcode-should-it-be-hashcode-nm-lcase-hashcode)

<a id="spotbugs-nm-lcase-tostring"></a>

### `spotbugs/NM_LCASE_TOSTRING`

A SpotBugs correctness pattern, `NM_LCASE_TOSTRING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename tostring() to toString() and add @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_LCASE_TOSTRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-defines-tostring-should-it-be-tostring-nm-lcase-tostring)

<a id="spotbugs-nm-method-constructor-confusion"></a>

### `spotbugs/NM_METHOD_CONSTRUCTOR_CONFUSION`

A SpotBugs correctness pattern, `NM_METHOD_CONSTRUCTOR_CONFUSION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the method, or drop the return type if it is meant to be a constructor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_METHOD_CONSTRUCTOR_CONFUSION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-apparent-method-constructor-confusion-nm-method-constructor-confusion)

<a id="spotbugs-nm-method-naming-convention"></a>

### `spotbugs/NM_METHOD_NAMING_CONVENTION`

A SpotBugs bad practice pattern, `NM_METHOD_NAMING_CONVENTION`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Name methods in lowerCamelCase, starting with a verb, such as parseOrder.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_METHOD_NAMING_CONVENTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-method-names-should-start-with-a-lower-case-letter-nm-method-naming-convention)

<a id="spotbugs-nm-same-simple-name-as-interface"></a>

### `spotbugs/NM_SAME_SIMPLE_NAME_AS_INTERFACE`

A SpotBugs bad practice pattern, `NM_SAME_SIMPLE_NAME_AS_INTERFACE`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the class a name different from the interface it extends or implements in another package, such as DefaultOrderStore.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_SAME_SIMPLE_NAME_AS_INTERFACE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-names-shouldn-t-shadow-simple-name-of-implemented-interface-nm-same-simple-name-as-interface)

<a id="spotbugs-nm-same-simple-name-as-superclass"></a>

### `spotbugs/NM_SAME_SIMPLE_NAME_AS_SUPERCLASS`

A SpotBugs bad practice pattern, `NM_SAME_SIMPLE_NAME_AS_SUPERCLASS`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the class a name different from its superclass in another package, such as ExtendedOrder.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_SAME_SIMPLE_NAME_AS_SUPERCLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-class-names-shouldn-t-shadow-simple-name-of-superclass-nm-same-simple-name-as-superclass)

<a id="spotbugs-nm-very-confusing"></a>

### `spotbugs/NM_VERY_CONFUSING`

A SpotBugs correctness pattern, `NM_VERY_CONFUSING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename one of the two methods so their names differ by more than capitalization.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_VERY_CONFUSING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-very-confusing-method-names-nm-very-confusing)

<a id="spotbugs-nm-very-confusing-intentional"></a>

### `spotbugs/NM_VERY_CONFUSING_INTENTIONAL`

A SpotBugs bad practice pattern, `NM_VERY_CONFUSING_INTENTIONAL`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename one of the two methods so they differ by more than letter case.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_VERY_CONFUSING_INTENTIONAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-very-confusing-method-names-but-perhaps-intentional-nm-very-confusing-intentional)

<a id="spotbugs-nm-wrong-package"></a>

### `spotbugs/NM_WRONG_PACKAGE`

A SpotBugs correctness pattern, `NM_WRONG_PACKAGE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Import the parameter type from the same package the superclass method uses, and add @Override so the compiler checks it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_WRONG_PACKAGE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-method-doesn-t-override-method-in-superclass-due-to-wrong-package-for-parameter-nm-wrong-package)

<a id="spotbugs-nm-wrong-package-intentional"></a>

### `spotbugs/NM_WRONG_PACKAGE_INTENTIONAL`

A SpotBugs bad practice pattern, `NM_WRONG_PACKAGE_INTENTIONAL`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Import the same type the superclass method declares and add @Override, so the method really overrides it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NM_WRONG_PACKAGE_INTENTIONAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nm-method-doesn-t-override-method-in-superclass-due-to-wrong-package-for-parameter-nm-wrong-package-intentional)

<a id="spotbugs-nn-naked-notify"></a>

### `spotbugs/NN_NAKED_NOTIFY`

A SpotBugs multithreaded correctness pattern, `NN_NAKED_NOTIFY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Change the shared state under the lock right before notify or notifyAll, so the waiter can see the new condition.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NN_NAKED_NOTIFY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#nn-naked-notify-nn-naked-notify)

<a id="spotbugs-no-notify-not-notifyall"></a>

### `spotbugs/NO_NOTIFY_NOT_NOTIFYALL`

A SpotBugs multithreaded correctness pattern, `NO_NOTIFY_NOT_NOTIFYALL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call notifyAll() instead of notify(), or use a Condition per predicate.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NO_NOTIFY_NOT_NOTIFYALL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#no-using-notify-rather-than-notifyall-no-notify-not-notifyall)

<a id="spotbugs-noise-field-reference"></a>

### `spotbugs/NOISE_FIELD_REFERENCE`

A SpotBugs noise pattern, `NOISE_FIELD_REFERENCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports a pattern SpotBugs uses to measure noise, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is SpotBugs' random noise detector, which only appears when that detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NOISE_FIELD_REFERENCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#noise-bogus-warning-about-a-field-reference-noise-field-reference)

<a id="spotbugs-noise-method-call"></a>

### `spotbugs/NOISE_METHOD_CALL`

A SpotBugs noise pattern, `NOISE_METHOD_CALL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports a pattern SpotBugs uses to measure noise, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is SpotBugs' random noise detector, which only appears when that detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NOISE_METHOD_CALL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#noise-bogus-warning-about-a-method-call-noise-method-call)

<a id="spotbugs-noise-null-dereference"></a>

### `spotbugs/NOISE_NULL_DEREFERENCE`

A SpotBugs noise pattern, `NOISE_NULL_DEREFERENCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports a pattern SpotBugs uses to measure noise, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is SpotBugs' random noise detector, which only appears when that detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NOISE_NULL_DEREFERENCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#noise-bogus-warning-about-a-null-pointer-dereference-noise-null-dereference)

<a id="spotbugs-noise-operation"></a>

### `spotbugs/NOISE_OPERATION`

A SpotBugs noise pattern, `NOISE_OPERATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports a pattern SpotBugs uses to measure noise, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is SpotBugs' random noise detector, which only appears when that detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NOISE_OPERATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#noise-bogus-warning-about-an-operation-noise-operation)

<a id="spotbugs-np-always-null"></a>

### `spotbugs/NP_ALWAYS_NULL`

A SpotBugs correctness pattern, `NP_ALWAYS_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign a real value before the dereference, or delete the dead branch; the variable is null on this path.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_ALWAYS_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-null-pointer-dereference-np-always-null)

<a id="spotbugs-np-always-null-exception"></a>

### `spotbugs/NP_ALWAYS_NULL_EXCEPTION`

A SpotBugs correctness pattern, `NP_ALWAYS_NULL_EXCEPTION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the path so the value is non-null before the dereference, or handle the null case before it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_ALWAYS_NULL_EXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-null-pointer-dereference-in-method-on-exception-path-np-always-null-exception)

<a id="spotbugs-np-argument-might-be-null"></a>

### `spotbugs/NP_ARGUMENT_MIGHT_BE_NULL`

A SpotBugs correctness pattern, `NP_ARGUMENT_MIGHT_BE_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the parameter for null inside this method before dereferencing it, since its contract allows null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_ARGUMENT_MIGHT_BE_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-does-not-check-for-null-argument-np-argument-might-be-null)

<a id="spotbugs-np-boolean-return-null"></a>

### `spotbugs/NP_BOOLEAN_RETURN_NULL`

A SpotBugs bad practice pattern, `NP_BOOLEAN_RETURN_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return Boolean.FALSE or TRUE, or change the return type to boolean or Optional\<Boolean>.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_BOOLEAN_RETURN_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-with-boolean-return-type-returns-explicit-null-np-boolean-return-null)

<a id="spotbugs-np-clone-could-return-null"></a>

### `spotbugs/NP_CLONE_COULD_RETURN_NULL`

A SpotBugs bad practice pattern, `NP_CLONE_COULD_RETURN_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return the copy from super.clone() or throw; never return null from clone.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_CLONE_COULD_RETURN_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-clone-method-may-return-null-np-clone-could-return-null)

<a id="spotbugs-np-closing-null"></a>

### `spotbugs/NP_CLOSING_NULL`

A SpotBugs correctness pattern, `NP_CLOSING_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Only close what was opened; open the resource in try-with-resources so it is never null at close.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_CLOSING_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-close-invoked-on-a-value-that-is-always-null-np-closing-null)

<a id="spotbugs-np-dereference-of-readline-value"></a>

### `spotbugs/NP_DEREFERENCE_OF_READLINE_VALUE`

A SpotBugs dodgy code pattern, `NP_DEREFERENCE_OF_READLINE_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign readLine() to a variable and test it for null before use, or iterate reader.lines().
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_DEREFERENCE_OF_READLINE_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-dereference-of-the-result-of-readline-without-nullcheck-np-dereference-of-readline-value)

<a id="spotbugs-np-equals-should-handle-null-argument"></a>

### `spotbugs/NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT`

A SpotBugs bad practice pattern, `NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Begin equals with an instanceof check, which is false for null, or use Objects.equals for each field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-equals-method-does-not-check-for-null-argument-np-equals-should-handle-null-argument)

<a id="spotbugs-np-guaranteed-deref"></a>

### `spotbugs/NP_GUARANTEED_DEREF`

A SpotBugs correctness pattern, `NP_GUARANTEED_DEREF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check for null and return or throw before the dereference; the null path always reaches it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_GUARANTEED_DEREF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-null-value-is-guaranteed-to-be-dereferenced-np-guaranteed-deref)

<a id="spotbugs-np-guaranteed-deref-on-exception-path"></a>

### `spotbugs/NP_GUARANTEED_DEREF_ON_EXCEPTION_PATH`

A SpotBugs correctness pattern, `NP_GUARANTEED_DEREF_ON_EXCEPTION_PATH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check for null in the catch or finally before dereferencing, or restructure with try-with-resources.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_GUARANTEED_DEREF_ON_EXCEPTION_PATH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-value-is-null-and-guaranteed-to-be-dereferenced-on-exception-path-np-guaranteed-deref-on-exception-path)

<a id="spotbugs-np-immediate-dereference-of-readline"></a>

### `spotbugs/NP_IMMEDIATE_DEREFERENCE_OF_READLINE`

A SpotBugs dodgy code pattern, `NP_IMMEDIATE_DEREFERENCE_OF_READLINE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign readLine() to a variable and test it for null before calling methods on it, or iterate reader.lines().
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_IMMEDIATE_DEREFERENCE_OF_READLINE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-immediate-dereference-of-the-result-of-readline-np-immediate-dereference-of-readline)

<a id="spotbugs-np-load-of-known-null-value"></a>

### `spotbugs/NP_LOAD_OF_KNOWN_NULL_VALUE`

A SpotBugs dodgy code pattern, `NP_LOAD_OF_KNOWN_NULL_VALUE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the use of the variable that is always null here, or fix the earlier branch that should have set it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_LOAD_OF_KNOWN_NULL_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-load-of-known-null-value-np-load-of-known-null-value)

<a id="spotbugs-np-method-parameter-relaxing-annotation"></a>

### `spotbugs/NP_METHOD_PARAMETER_RELAXING_ANNOTATION`

A SpotBugs dodgy code pattern, `NP_METHOD_PARAMETER_RELAXING_ANNOTATION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the override's parameter the same nullness annotation as the method it overrides.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_METHOD_PARAMETER_RELAXING_ANNOTATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-tightens-nullness-annotation-on-parameter-np-method-parameter-relaxing-annotation)

<a id="spotbugs-np-method-parameter-tightens-annotation"></a>

### `spotbugs/NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION`

A SpotBugs dodgy code pattern, `NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the override's parameter the same nullness annotation as the method it overrides, and handle null if the parent allows it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-tightens-nullness-annotation-on-parameter-np-method-parameter-tightens-annotation)

<a id="spotbugs-np-method-return-relaxing-annotation"></a>

### `spotbugs/NP_METHOD_RETURN_RELAXING_ANNOTATION`

A SpotBugs dodgy code pattern, `NP_METHOD_RETURN_RELAXING_ANNOTATION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Keep the override's return nullness as strict as the parent's: return a non-null value, or change the parent's contract.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_METHOD_RETURN_RELAXING_ANNOTATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-relaxes-nullness-annotation-on-return-value-np-method-return-relaxing-annotation)

<a id="spotbugs-np-nonnull-field-not-initialized-in-constructor"></a>

### `spotbugs/NP_NONNULL_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR`

A SpotBugs correctness pattern, `NP_NONNULL_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field in every constructor, or make it a final field set from a constructor parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NONNULL_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-non-null-field-is-not-initialized-np-nonnull-field-not-initialized-in-constructor)

<a id="spotbugs-np-nonnull-param-violation"></a>

### `spotbugs/NP_NONNULL_PARAM_VIOLATION`

A SpotBugs correctness pattern, `NP_NONNULL_PARAM_VIOLATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a non-null value, or change the callee to accept null explicitly; the parameter is declared non-null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NONNULL_PARAM_VIOLATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-call-passes-null-to-a-non-null-parameter-np-nonnull-param-violation)

<a id="spotbugs-np-nonnull-return-violation"></a>

### `spotbugs/NP_NONNULL_RETURN_VIOLATION`

A SpotBugs correctness pattern, `NP_NONNULL_RETURN_VIOLATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return a non-null value, such as List.of(), Optional.empty() or an empty string, instead of null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NONNULL_RETURN_VIOLATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-may-return-null-but-is-declared-nonnull-np-nonnull-return-violation)

<a id="spotbugs-np-null-instanceof"></a>

### `spotbugs/NP_NULL_INSTANCEOF`

A SpotBugs correctness pattern, `NP_NULL_INSTANCEOF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the instanceof test; the value is null here, so it is always false.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_INSTANCEOF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-a-known-null-value-is-checked-to-see-if-it-is-an-instance-of-a-type-np-null-instanceof)

<a id="spotbugs-np-null-on-some-path"></a>

### `spotbugs/NP_NULL_ON_SOME_PATH`

A SpotBugs correctness pattern, `NP_NULL_ON_SOME_PATH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add a null check that returns or throws before the dereference, or make the value non-null on every path.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_ON_SOME_PATH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-possible-null-pointer-dereference-np-null-on-some-path)

<a id="spotbugs-np-null-on-some-path-exception"></a>

### `spotbugs/NP_NULL_ON_SOME_PATH_EXCEPTION`

A SpotBugs correctness pattern, `NP_NULL_ON_SOME_PATH_EXCEPTION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the value for null in the catch or finally block before using it, or initialize it before the try.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_ON_SOME_PATH_EXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-possible-null-pointer-dereference-in-method-on-exception-path-np-null-on-some-path-exception)

<a id="spotbugs-np-null-on-some-path-from-return-value"></a>

### `spotbugs/NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE`

A SpotBugs dodgy code pattern, `NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the returned value for null before dereferencing it, or make the callee return Optional or an empty collection.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-possible-null-pointer-dereference-due-to-return-value-of-called-method-np-null-on-some-path-from-return-value)

<a id="spotbugs-np-null-on-some-path-might-be-infeasible"></a>

### `spotbugs/NP_NULL_ON_SOME_PATH_MIGHT_BE_INFEASIBLE`

A SpotBugs dodgy code pattern, `NP_NULL_ON_SOME_PATH_MIGHT_BE_INFEASIBLE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard the dereference with a null check, or restructure so the branch that can hold null never reaches it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_ON_SOME_PATH_MIGHT_BE_INFEASIBLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-possible-null-pointer-dereference-on-branch-that-might-be-infeasible-np-null-on-some-path-might-be-infeasible)

<a id="spotbugs-np-null-param-deref"></a>

### `spotbugs/NP_NULL_PARAM_DEREF`

A SpotBugs correctness pattern, `NP_NULL_PARAM_DEREF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a non-null value; the callee dereferences the parameter without a null check.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_PARAM_DEREF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-call-passes-null-for-non-null-parameter-np-null-param-deref)

<a id="spotbugs-np-null-param-deref-all-targets-dangerous"></a>

### `spotbugs/NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS`

A SpotBugs correctness pattern, `NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a non-null value; every possible target dereferences this parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-call-passes-null-for-non-null-parameter-np-null-param-deref-all-targets-dangerous)

<a id="spotbugs-np-null-param-deref-nonvirtual"></a>

### `spotbugs/NP_NULL_PARAM_DEREF_NONVIRTUAL`

A SpotBugs correctness pattern, `NP_NULL_PARAM_DEREF_NONVIRTUAL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a non-null value; the called method dereferences this parameter without a null check.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_NULL_PARAM_DEREF_NONVIRTUAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-non-virtual-method-call-passes-null-for-non-null-parameter-np-null-param-deref-nonvirtual)

<a id="spotbugs-np-optional-return-null"></a>

### `spotbugs/NP_OPTIONAL_RETURN_NULL`

A SpotBugs correctness pattern, `NP_OPTIONAL_RETURN_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return Optional.empty() instead of null from a method that returns Optional.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_OPTIONAL_RETURN_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-method-with-optional-return-type-returns-explicit-null-np-optional-return-null)

<a id="spotbugs-np-parameter-must-be-nonnull-but-marked-as-nullable"></a>

### `spotbugs/NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE`

A SpotBugs dodgy code pattern, `NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the nullable annotation from the parameter, or check it for null before the dereference.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_PARAMETER_MUST_BE_NONNULL_BUT_MARKED_AS_NULLABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-parameter-must-be-non-null-but-is-marked-as-nullable-np-parameter-must-be-nonnull-but-marked-as-nullable)

<a id="spotbugs-np-store-into-nonnull-field"></a>

### `spotbugs/NP_STORE_INTO_NONNULL_FIELD`

A SpotBugs correctness pattern, `NP_STORE_INTO_NONNULL_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store a non-null value, or drop the non-null annotation if the field can legitimately be null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_STORE_INTO_NONNULL_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-store-of-null-value-into-field-annotated-nonnull-np-store-into-nonnull-field)

<a id="spotbugs-np-sync-and-null-check-field"></a>

### `spotbugs/NP_SYNC_AND_NULL_CHECK_FIELD`

A SpotBugs multithreaded correctness pattern, `NP_SYNC_AND_NULL_CHECK_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the field final and non-null, and synchronize on a separate private final lock Object.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_SYNC_AND_NULL_CHECK_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-synchronize-and-null-check-on-the-same-field-np-sync-and-null-check-field)

<a id="spotbugs-np-tostring-could-return-null"></a>

### `spotbugs/NP_TOSTRING_COULD_RETURN_NULL`

A SpotBugs bad practice pattern, `NP_TOSTRING_COULD_RETURN_NULL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return an empty string or String.valueOf(field) from toString, never null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_TOSTRING_COULD_RETURN_NULL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-tostring-method-may-return-null-np-tostring-could-return-null)

<a id="spotbugs-np-unwritten-field"></a>

### `spotbugs/NP_UNWRITTEN_FIELD`

A SpotBugs correctness pattern, `NP_UNWRITTEN_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field somewhere, or delete it; reading a never-written field always yields null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_UNWRITTEN_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-read-of-unwritten-field-np-unwritten-field)

<a id="spotbugs-np-unwritten-public-or-protected-field"></a>

### `spotbugs/NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD`

A SpotBugs dodgy code pattern, `NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field in the constructor and make it private final, or remove it if nothing sets it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#np-read-of-unwritten-public-or-protected-field-np-unwritten-public-or-protected-field)

<a id="spotbugs-ns-dangerous-non-short-circuit"></a>

### `spotbugs/NS_DANGEROUS_NON_SHORT_CIRCUIT`

A SpotBugs dodgy code pattern, `NS_DANGEROUS_NON_SHORT_CIRCUIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use && or || so the right side is skipped when the left side already decides the result or guards against null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NS_DANGEROUS_NON_SHORT_CIRCUIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ns-potentially-dangerous-use-of-non-short-circuit-logic-ns-dangerous-non-short-circuit)

<a id="spotbugs-ns-non-short-circuit"></a>

### `spotbugs/NS_NON_SHORT_CIRCUIT`

A SpotBugs dodgy code pattern, `NS_NON_SHORT_CIRCUIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use && or || instead of & or | on booleans, so the right side runs only when needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/NS_NON_SHORT_CIRCUIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ns-questionable-use-of-non-short-circuit-logic-ns-non-short-circuit)

<a id="spotbugs-obl-unsatisfied-obligation"></a>

### `spotbugs/OBL_UNSATISFIED_OBLIGATION`

A SpotBugs experimental pattern, `OBL_UNSATISFIED_OBLIGATION`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Open the stream, connection or other resource in try-with-resources so it closes on every path; a resource handed to its owner is the exception case.
- **Exception:** If this is intended, add `{"rule":"spotbugs/OBL_UNSATISFIED_OBLIGATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#obl-method-may-fail-to-clean-up-stream-or-resource-obl-unsatisfied-obligation)

<a id="spotbugs-obl-unsatisfied-obligation-exception-edge"></a>

### `spotbugs/OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE`

A SpotBugs experimental pattern, `OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Open the stream, connection or other resource in try-with-resources so it closes when an exception is thrown.
- **Exception:** If this is intended, add `{"rule":"spotbugs/OBL_UNSATISFIED_OBLIGATION_EXCEPTION_EDGE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#obl-method-may-fail-to-clean-up-stream-or-resource-on-checked-exception-obl-unsatisfied-obligation-exception-edge)

<a id="spotbugs-odr-open-database-resource"></a>

### `spotbugs/ODR_OPEN_DATABASE_RESOURCE`

A SpotBugs bad practice pattern, `ODR_OPEN_DATABASE_RESOURCE`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Open the Connection, Statement and ResultSet in try-with-resources so each closes on every path.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ODR_OPEN_DATABASE_RESOURCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#odr-method-may-fail-to-close-database-resource-odr-open-database-resource)

<a id="spotbugs-odr-open-database-resource-exception-path"></a>

### `spotbugs/ODR_OPEN_DATABASE_RESOURCE_EXCEPTION_PATH`

A SpotBugs bad practice pattern, `ODR_OPEN_DATABASE_RESOURCE_EXCEPTION_PATH`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Open the Connection, Statement and ResultSet in try-with-resources so each closes when an exception is thrown.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ODR_OPEN_DATABASE_RESOURCE_EXCEPTION_PATH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#odr-method-may-fail-to-close-database-resource-on-exception-odr-open-database-resource-exception-path)

<a id="spotbugs-os-open-stream"></a>

### `spotbugs/OS_OPEN_STREAM`

A SpotBugs bad practice pattern, `OS_OPEN_STREAM`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Open the stream in try-with-resources so it closes on every path.
- **Exception:** If this is intended, add `{"rule":"spotbugs/OS_OPEN_STREAM","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#os-method-may-fail-to-close-stream-os-open-stream)

<a id="spotbugs-os-open-stream-exception-path"></a>

### `spotbugs/OS_OPEN_STREAM_EXCEPTION_PATH`

A SpotBugs bad practice pattern, `OS_OPEN_STREAM_EXCEPTION_PATH`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Open the stream in try-with-resources so it closes when an exception is thrown.
- **Exception:** If this is intended, add `{"rule":"spotbugs/OS_OPEN_STREAM_EXCEPTION_PATH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#os-method-may-fail-to-close-stream-on-exception-os-open-stream-exception-path)

<a id="spotbugs-overriding-methods-must-invoke-super"></a>

### `spotbugs/OVERRIDING_METHODS_MUST_INVOKE_SUPER`

A SpotBugs correctness pattern, `OVERRIDING_METHODS_MUST_INVOKE_SUPER`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call super.method(...) in the override, because the overridden method is annotated to require it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/OVERRIDING_METHODS_MUST_INVOKE_SUPER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#cn-super-method-is-annotated-with-overridingmethodsmustinvokesuper-but-the-overriding-method-isn-t-calling-the-super-method-overriding-methods-must-invoke-super)

<a id="spotbugs-pa-public-array-attribute"></a>

### `spotbugs/PA_PUBLIC_ARRAY_ATTRIBUTE`

A SpotBugs bad practice pattern, `PA_PUBLIC_ARRAY_ATTRIBUTE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the array field private and final, and return a clone from an accessor or an immutable List.of(...).
- **Exception:** If this is intended, add `{"rule":"spotbugs/PA_PUBLIC_ARRAY_ATTRIBUTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pa-array-type-field-is-public-pa-public-array-attribute)

<a id="spotbugs-pa-public-mutable-object-attribute"></a>

### `spotbugs/PA_PUBLIC_MUTABLE_OBJECT_ATTRIBUTE`

A SpotBugs bad practice pattern, `PA_PUBLIC_MUTABLE_OBJECT_ATTRIBUTE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the field private and final, and expose an immutable copy such as List.copyOf(items) from an accessor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PA_PUBLIC_MUTABLE_OBJECT_ATTRIBUTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pa-mutable-object-type-field-is-public-pa-public-mutable-object-attribute)

<a id="spotbugs-pa-public-primitive-attribute"></a>

### `spotbugs/PA_PUBLIC_PRIMITIVE_ATTRIBUTE`

A SpotBugs bad practice pattern, `PA_PUBLIC_PRIMITIVE_ATTRIBUTE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the field private and final with an accessor, or turn the class into a record.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PA_PUBLIC_PRIMITIVE_ATTRIBUTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pa-primitive-field-is-public-pa-public-primitive-attribute)

<a id="spotbugs-perm-super-not-called-in-getpermissions"></a>

### `spotbugs/PERM_SUPER_NOT_CALLED_IN_GETPERMISSIONS`

A SpotBugs malicious code vulnerability pattern, `PERM_SUPER_NOT_CALLED_IN_GETPERMISSIONS`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call super.getPermissions(codeSource) in getPermissions and add to the permissions it returns.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PERM_SUPER_NOT_CALLED_IN_GETPERMISSIONS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#perm-custom-class-loader-does-not-call-its-superclass-s-getpermissions-perm-super-not-called-in-getpermissions)

<a id="spotbugs-pi-do-not-reuse-public-identifiers-class-names"></a>

### `spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_CLASS_NAMES`

A SpotBugs bad practice pattern, `PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_CLASS_NAMES`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the class so it does not match a JDK type such as List, Optional or Entry; use a domain name like OrderList.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_CLASS_NAMES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pi-do-not-reuse-public-identifiers-from-jsl-as-class-name-pi-do-not-reuse-public-identifiers-class-names)

<a id="spotbugs-pi-do-not-reuse-public-identifiers-field-names"></a>

### `spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_FIELD_NAMES`

A SpotBugs bad practice pattern, `PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_FIELD_NAMES`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the field so it does not match a JDK class name; use a domain name such as orderList.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_FIELD_NAMES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pi-do-not-reuse-public-identifiers-from-jsl-as-field-name-pi-do-not-reuse-public-identifiers-field-names)

<a id="spotbugs-pi-do-not-reuse-public-identifiers-local-variable-names"></a>

### `spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_LOCAL_VARIABLE_NAMES`

A SpotBugs bad practice pattern, `PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_LOCAL_VARIABLE_NAMES`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the local so it does not match a JDK class name; use a domain name such as orderList.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_LOCAL_VARIABLE_NAMES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pi-do-not-reuse-public-identifiers-from-jsl-as-method-name-pi-do-not-reuse-public-identifiers-local-variable-names)

<a id="spotbugs-pi-do-not-reuse-public-identifiers-method-names"></a>

### `spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_METHOD_NAMES`

A SpotBugs bad practice pattern, `PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_METHOD_NAMES`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Rename the method so it does not match a JDK class name; use a domain verb such as parseOrder.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PI_DO_NOT_REUSE_PUBLIC_IDENTIFIERS_METHOD_NAMES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pi-do-not-reuse-public-identifiers-from-jsl-as-method-name-pi-do-not-reuse-public-identifiers-method-names)

<a id="spotbugs-ps-public-semaphores"></a>

### `spotbugs/PS_PUBLIC_SEMAPHORES`

A SpotBugs dodgy code pattern, `PS_PUBLIC_SEMAPHORES`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize and call wait and notify on a private final lock Object, not on this.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PS_PUBLIC_SEMAPHORES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ps-class-exposes-synchronization-and-semaphores-in-its-public-interface-ps-public-semaphores)

<a id="spotbugs-pt-absolute-path-traversal"></a>

### `spotbugs/PT_ABSOLUTE_PATH_TRAVERSAL`

A SpotBugs security pattern, `PT_ABSOLUTE_PATH_TRAVERSAL`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Resolve the user value against a fixed base with Path.resolve, normalize it, and check startsWith(base) before opening.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PT_ABSOLUTE_PATH_TRAVERSAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pt-absolute-path-traversal-in-servlet-pt-absolute-path-traversal)

<a id="spotbugs-pt-relative-path-traversal"></a>

### `spotbugs/PT_RELATIVE_PATH_TRAVERSAL`

A SpotBugs security pattern, `PT_RELATIVE_PATH_TRAVERSAL`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Resolve the user value against a fixed base with Path.resolve, normalize it, and check startsWith(base) before opening.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PT_RELATIVE_PATH_TRAVERSAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pt-relative-path-traversal-in-servlet-pt-relative-path-traversal)

<a id="spotbugs-pz-dont-reuse-entry-objects-in-iterators"></a>

### `spotbugs/PZ_DONT_REUSE_ENTRY_OBJECTS_IN_ITERATORS`

A SpotBugs bad practice pattern, `PZ_DONT_REUSE_ENTRY_OBJECTS_IN_ITERATORS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return a new Map.Entry on each next() call, such as Map.entry(k, v), instead of making the iterator itself the entry.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PZ_DONT_REUSE_ENTRY_OBJECTS_IN_ITERATORS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pz-don-t-reuse-entry-objects-in-iterators-pz-dont-reuse-entry-objects-in-iterators)

<a id="spotbugs-pzla-prefer-zero-length-arrays"></a>

### `spotbugs/PZLA_PREFER_ZERO_LENGTH_ARRAYS`

A SpotBugs dodgy code pattern, `PZLA_PREFER_ZERO_LENGTH_ARRAYS`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Return an empty array (a static final zero-length constant) or List.of() instead of null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/PZLA_PREFER_ZERO_LENGTH_ARRAYS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#pzla-consider-returning-a-zero-length-array-rather-than-null-pzla-prefer-zero-length-arrays)

<a id="spotbugs-qba-questionable-boolean-assignment"></a>

### `spotbugs/QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT`

A SpotBugs correctness pattern, `QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write the comparison with == or just the boolean: if (flag), not if (flag = true).
- **Exception:** If this is intended, add `{"rule":"spotbugs/QBA_QUESTIONABLE_BOOLEAN_ASSIGNMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#qba-method-assigns-boolean-literal-in-boolean-expression-qba-questionable-boolean-assignment)

<a id="spotbugs-qf-questionable-for-loop"></a>

### `spotbugs/QF_QUESTIONABLE_FOR_LOOP`

A SpotBugs dodgy code pattern, `QF_QUESTIONABLE_FOR_LOOP`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test and increment the same variable the loop declares, or write a for-each loop.
- **Exception:** If this is intended, add `{"rule":"spotbugs/QF_QUESTIONABLE_FOR_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#qf-complicated-subtle-or-wrong-increment-in-for-loop-qf-questionable-for-loop)

<a id="spotbugs-range-array-index"></a>

### `spotbugs/RANGE_ARRAY_INDEX`

A SpotBugs correctness pattern, `RANGE_ARRAY_INDEX`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the index is within 0 and array.length - 1 before the access, or fix the index computation.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RANGE_ARRAY_INDEX","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#range-array-index-is-out-of-bounds-range-array-index)

<a id="spotbugs-range-array-length"></a>

### `spotbugs/RANGE_ARRAY_LENGTH`

A SpotBugs correctness pattern, `RANGE_ARRAY_LENGTH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a length that fits the array (offset + length \<= array.length), or fix the computation.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RANGE_ARRAY_LENGTH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#range-array-length-is-out-of-bounds-range-array-length)

<a id="spotbugs-range-array-offset"></a>

### `spotbugs/RANGE_ARRAY_OFFSET`

A SpotBugs correctness pattern, `RANGE_ARRAY_OFFSET`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass an offset between 0 and array.length, or fix the computation.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RANGE_ARRAY_OFFSET","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#range-array-offset-is-out-of-bounds-range-array-offset)

<a id="spotbugs-range-string-index"></a>

### `spotbugs/RANGE_STRING_INDEX`

A SpotBugs correctness pattern, `RANGE_STRING_INDEX`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the index is within 0 and length() before calling charAt or substring, or fix the computation.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RANGE_STRING_INDEX","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#range-string-index-is-out-of-bounds-range-string-index)

<a id="spotbugs-rc-ref-comparison"></a>

### `spotbugs/RC_REF_COMPARISON`

A SpotBugs correctness pattern, `RC_REF_COMPARISON`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare boxed values with equals, or unbox them first; == on Integer, Long or Boolean compares references.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RC_REF_COMPARISON","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rc-suspicious-reference-comparison-rc-ref-comparison)

<a id="spotbugs-rc-ref-comparison-bad-practice"></a>

### `spotbugs/RC_REF_COMPARISON_BAD_PRACTICE`

A SpotBugs bad practice pattern, `RC_REF_COMPARISON_BAD_PRACTICE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare with equals, for example a.equals(b) or Objects.equals(a, b), instead of == on boxed values.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RC_REF_COMPARISON_BAD_PRACTICE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rc-suspicious-reference-comparison-to-constant-rc-ref-comparison-bad-practice)

<a id="spotbugs-rc-ref-comparison-bad-practice-boolean"></a>

### `spotbugs/RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN`

A SpotBugs bad practice pattern, `RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare with Boolean.TRUE.equals(x) or unbox to a primitive boolean, not == between Boolean objects.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rc-suspicious-reference-comparison-of-boolean-values-rc-ref-comparison-bad-practice-boolean)

<a id="spotbugs-rcn-redundant-comparison-of-null-and-nonnull-value"></a>

### `spotbugs/RCN_REDUNDANT_COMPARISON_OF_NULL_AND_NONNULL_VALUE`

A SpotBugs dodgy code pattern, `RCN_REDUNDANT_COMPARISON_OF_NULL_AND_NONNULL_VALUE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the null comparison on a value that cannot be null here, or fix the earlier assumption.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RCN_REDUNDANT_COMPARISON_OF_NULL_AND_NONNULL_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rcn-redundant-comparison-of-non-null-value-to-null-rcn-redundant-comparison-of-null-and-nonnull-value)

<a id="spotbugs-rcn-redundant-comparison-two-null-values"></a>

### `spotbugs/RCN_REDUNDANT_COMPARISON_TWO_NULL_VALUES`

A SpotBugs dodgy code pattern, `RCN_REDUNDANT_COMPARISON_TWO_NULL_VALUES`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the comparison of two values that are both null here, or fix the earlier assignment that made them so.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RCN_REDUNDANT_COMPARISON_TWO_NULL_VALUES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rcn-redundant-comparison-of-two-null-values-rcn-redundant-comparison-two-null-values)

<a id="spotbugs-rcn-redundant-nullcheck-of-nonnull-value"></a>

### `spotbugs/RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE`

A SpotBugs dodgy code pattern, `RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the null check on a value that cannot be null here, or fix the earlier code that made that assumption.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rcn-redundant-nullcheck-of-value-known-to-be-non-null-rcn-redundant-nullcheck-of-nonnull-value)

<a id="spotbugs-rcn-redundant-nullcheck-of-null-value"></a>

### `spotbugs/RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE`

A SpotBugs dodgy code pattern, `RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the null check on a value that is always null here, and fix the earlier code that left it null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rcn-redundant-nullcheck-of-value-known-to-be-null-rcn-redundant-nullcheck-of-null-value)

<a id="spotbugs-rcn-redundant-nullcheck-would-have-been-a-npe"></a>

### `spotbugs/RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE`

A SpotBugs correctness pattern, `RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move the null check ahead of the dereference, or remove it if the value can never be null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rcn-nullcheck-of-value-previously-dereferenced-rcn-redundant-nullcheck-would-have-been-a-npe)

<a id="spotbugs-re-bad-syntax-for-regular-expression"></a>

### `spotbugs/RE_BAD_SYNTAX_FOR_REGULAR_EXPRESSION`

A SpotBugs correctness pattern, `RE_BAD_SYNTAX_FOR_REGULAR_EXPRESSION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Correct the pattern, or build it with Pattern.quote for literal text; test it with a unit test.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RE_BAD_SYNTAX_FOR_REGULAR_EXPRESSION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#re-invalid-syntax-for-regular-expression-re-bad-syntax-for-regular-expression)

<a id="spotbugs-re-cant-use-file-separator-as-regular-expression"></a>

### `spotbugs/RE_CANT_USE_FILE_SEPARATOR_AS_REGULAR_EXPRESSION`

A SpotBugs correctness pattern, `RE_CANT_USE_FILE_SEPARATOR_AS_REGULAR_EXPRESSION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Pattern.quote(File.separator), or work on Path and call getFileName and getParent instead of splitting.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RE_CANT_USE_FILE_SEPARATOR_AS_REGULAR_EXPRESSION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#re-file-separator-used-for-regular-expression-re-cant-use-file-separator-as-regular-expression)

<a id="spotbugs-re-possible-unintended-pattern"></a>

### `spotbugs/RE_POSSIBLE_UNINTENDED_PATTERN`

A SpotBugs correctness pattern, `RE_POSSIBLE_UNINTENDED_PATTERN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Escape the dot or quote the text, split(Pattern.quote(".")), or pass a real regex; "." matches every character.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RE_POSSIBLE_UNINTENDED_PATTERN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#re-or-used-for-regular-expression-re-possible-unintended-pattern)

<a id="spotbugs-rec-catch-exception"></a>

### `spotbugs/REC_CATCH_EXCEPTION`

A SpotBugs dodgy code pattern, `REC_CATCH_EXCEPTION`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Catch the specific checked exceptions the try block throws, so runtime exceptions propagate.
- **Exception:** If this is intended, add `{"rule":"spotbugs/REC_CATCH_EXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rec-exception-is-caught-when-exception-is-not-thrown-rec-catch-exception)

<a id="spotbugs-reflc-reflection-may-increase-accessibility-of-class"></a>

### `spotbugs/REFLC_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_CLASS`

A SpotBugs malicious code vulnerability pattern, `REFLC_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_CLASS`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Avoid reflection on classes that are not public; use a public API, a MethodHandles.Lookup, or an interface.
- **Exception:** If this is intended, add `{"rule":"spotbugs/REFLC_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#reflc-public-method-uses-reflection-to-create-a-class-it-gets-in-its-parameter-which-could-increase-the-accessibility-of-any-class-reflc-reflection-may-increase-accessibility-of-class)

<a id="spotbugs-reflf-reflection-may-increase-accessibility-of-field"></a>

### `spotbugs/REFLF_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_FIELD`

A SpotBugs malicious code vulnerability pattern, `REFLF_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_FIELD`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Avoid setAccessible on fields; use a public accessor, a MethodHandles.Lookup, or a VarHandle.
- **Exception:** If this is intended, add `{"rule":"spotbugs/REFLF_REFLECTION_MAY_INCREASE_ACCESSIBILITY_OF_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#reflf-public-method-uses-reflection-to-modify-a-field-it-gets-in-its-parameter-which-could-increase-the-accessibility-of-any-class-reflf-reflection-may-increase-accessibility-of-field)

<a id="spotbugs-ri-redundant-interfaces"></a>

### `spotbugs/RI_REDUNDANT_INTERFACES`

A SpotBugs dodgy code pattern, `RI_REDUNDANT_INTERFACES`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the interface from the implements clause, since the superclass already implements it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RI_REDUNDANT_INTERFACES","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ri-class-implements-same-interface-as-superclass-ri-redundant-interfaces)

<a id="spotbugs-rpc-repeated-conditional-test"></a>

### `spotbugs/RpC_REPEATED_CONDITIONAL_TEST`

A SpotBugs correctness pattern, `RpC_REPEATED_CONDITIONAL_TEST`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Fix the repeated condition so the second test checks something different, or delete it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RpC_REPEATED_CONDITIONAL_TEST","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rpc-repeated-conditional-tests-rpc-repeated-conditional-test)

<a id="spotbugs-rr-not-checked"></a>

### `spotbugs/RR_NOT_CHECKED`

A SpotBugs bad practice pattern, `RR_NOT_CHECKED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the count returned by read(buf) in a loop, or use readNBytes or readAllBytes, so short reads are handled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RR_NOT_CHECKED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rr-method-ignores-results-of-inputstream-read-rr-not-checked)

<a id="spotbugs-rs-readobject-sync"></a>

### `spotbugs/RS_READOBJECT_SYNC`

A SpotBugs multithreaded correctness pattern, `RS_READOBJECT_SYNC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove synchronized from readObject; the object being deserialized is not shared yet.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RS_READOBJECT_SYNC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rs-class-s-readobject-method-is-synchronized-rs-readobject-sync)

<a id="spotbugs-ru-invoke-run"></a>

### `spotbugs/RU_INVOKE_RUN`

A SpotBugs multithreaded correctness pattern, `RU_INVOKE_RUN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call start() to run in a new thread, or submit the Runnable to an ExecutorService; run() executes on the current thread.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RU_INVOKE_RUN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ru-invokes-run-on-a-thread-did-you-mean-to-start-it-instead-ru-invoke-run)

<a id="spotbugs-rv-01-to-int"></a>

### `spotbugs/RV_01_TO_INT`

A SpotBugs correctness pattern, `RV_01_TO_INT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Cast after the multiplication: (int) (Math.random() \* n), or use ThreadLocalRandom.current().nextInt(n).
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_01_TO_INT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-random-value-from-0-to-1-is-coerced-to-the-integer-0-rv-01-to-int)

<a id="spotbugs-rv-absolute-value-of-hashcode"></a>

### `spotbugs/RV_ABSOLUTE_VALUE_OF_HASHCODE`

A SpotBugs correctness pattern, `RV_ABSOLUTE_VALUE_OF_HASHCODE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Math.floorMod(x.hashCode(), n); Math.abs of Integer.MIN_VALUE is still negative.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_ABSOLUTE_VALUE_OF_HASHCODE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-bad-attempt-to-compute-absolute-value-of-signed-32-bit-hashcode-rv-absolute-value-of-hashcode)

<a id="spotbugs-rv-absolute-value-of-random-int"></a>

### `spotbugs/RV_ABSOLUTE_VALUE_OF_RANDOM_INT`

A SpotBugs correctness pattern, `RV_ABSOLUTE_VALUE_OF_RANDOM_INT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use random.nextInt(n), which is never negative, instead of Math.abs(random.nextInt()) % n.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_ABSOLUTE_VALUE_OF_RANDOM_INT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-bad-attempt-to-compute-absolute-value-of-signed-random-integer-rv-absolute-value-of-random-int)

<a id="spotbugs-rv-check-compareto-for-specific-return-value"></a>

### `spotbugs/RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE`

A SpotBugs correctness pattern, `RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test only the sign: compareTo(x) \< 0, == 0 or > 0, never == 1 or == -1.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_CHECK_COMPARETO_FOR_SPECIFIC_RETURN_VALUE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-code-checks-for-specific-values-returned-by-compareto-rv-check-compareto-for-specific-return-value)

<a id="spotbugs-rv-check-for-positive-indexof"></a>

### `spotbugs/RV_CHECK_FOR_POSITIVE_INDEXOF`

A SpotBugs dodgy code pattern, `RV_CHECK_FOR_POSITIVE_INDEXOF`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test indexOf(x) >= 0 or use contains(x); indexOf(x) > 0 misses a match at position 0.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_CHECK_FOR_POSITIVE_INDEXOF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-method-checks-to-see-if-result-of-string-indexof-is-positive-rv-check-for-positive-indexof)

<a id="spotbugs-rv-dont-just-null-check-readline"></a>

### `spotbugs/RV_DONT_JUST_NULL_CHECK_READLINE`

A SpotBugs dodgy code pattern, `RV_DONT_JUST_NULL_CHECK_READLINE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign readLine() to a variable in the loop condition and use that variable, so no line is discarded.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_DONT_JUST_NULL_CHECK_READLINE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-method-discards-result-of-readline-after-checking-if-it-is-non-null-rv-dont-just-null-check-readline)

<a id="spotbugs-rv-exception-not-thrown"></a>

### `spotbugs/RV_EXCEPTION_NOT_THROWN`

A SpotBugs correctness pattern, `RV_EXCEPTION_NOT_THROWN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add throw before new SomeException(...), or delete the unused exception.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_EXCEPTION_NOT_THROWN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-exception-created-and-dropped-rather-than-thrown-rv-exception-not-thrown)

<a id="spotbugs-rv-negating-result-of-compareto"></a>

### `spotbugs/RV_NEGATING_RESULT_OF_COMPARETO`

A SpotBugs bad practice pattern, `RV_NEGATING_RESULT_OF_COMPARETO`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Swap the operands, compare(b, a) or b.compareTo(a), instead of negating a compareTo result.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_NEGATING_RESULT_OF_COMPARETO","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-negating-the-result-of-compareto-compare-rv-negating-result-of-compareto)

<a id="spotbugs-rv-rem-of-hashcode"></a>

### `spotbugs/RV_REM_OF_HASHCODE`

A SpotBugs dodgy code pattern, `RV_REM_OF_HASHCODE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use Math.floorMod(x.hashCode(), n), because hashCode() can be negative.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_REM_OF_HASHCODE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-remainder-of-hashcode-could-be-negative-rv-rem-of-hashcode)

<a id="spotbugs-rv-rem-of-random-int"></a>

### `spotbugs/RV_REM_OF_RANDOM_INT`

A SpotBugs dodgy code pattern, `RV_REM_OF_RANDOM_INT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call random.nextInt(n) for a bounded value; nextInt() % n can be negative.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_REM_OF_RANDOM_INT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-remainder-of-32-bit-signed-random-integer-rv-rem-of-random-int)

<a id="spotbugs-rv-return-value-ignored"></a>

### `spotbugs/RV_RETURN_VALUE_IGNORED`

A SpotBugs correctness pattern, `RV_RETURN_VALUE_IGNORED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the returned value, e.g. assign it: s = s.trim(); the call does not change the receiver.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_RETURN_VALUE_IGNORED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-method-ignores-return-value-rv-return-value-ignored)

<a id="spotbugs-rv-return-value-ignored-bad-practice"></a>

### `spotbugs/RV_RETURN_VALUE_IGNORED_BAD_PRACTICE`

A SpotBugs bad practice pattern, `RV_RETURN_VALUE_IGNORED_BAD_PRACTICE`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the return value: check the boolean from File.delete or mkdirs, or call Files.delete or Files.createDirectories, which throw.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_RETURN_VALUE_IGNORED_BAD_PRACTICE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-method-ignores-exceptional-return-value-rv-return-value-ignored-bad-practice)

<a id="spotbugs-rv-return-value-ignored-inferred"></a>

### `spotbugs/RV_RETURN_VALUE_IGNORED_INFERRED`

A SpotBugs dodgy code pattern, `RV_RETURN_VALUE_IGNORED_INFERRED`.

- **Labels:** reliability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the returned value, or remove the call when it only produces a value.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_RETURN_VALUE_IGNORED_INFERRED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-method-ignores-return-value-is-this-ok-rv-return-value-ignored-inferred)

<a id="spotbugs-rv-return-value-ignored-no-side-effect"></a>

### `spotbugs/RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT`

A SpotBugs dodgy code pattern, `RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the returned value, or delete the call; the method has no other effect.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_RETURN_VALUE_IGNORED_NO_SIDE_EFFECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-return-value-of-method-without-side-effect-is-ignored-rv-return-value-ignored-no-side-effect)

<a id="spotbugs-rv-return-value-of-putifabsent-ignored"></a>

### `spotbugs/RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED`

A SpotBugs multithreaded correctness pattern, `RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use the value putIfAbsent returns (the existing entry), or call computeIfAbsent and use its result.
- **Exception:** If this is intended, add `{"rule":"spotbugs/RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rv-return-value-of-putifabsent-ignored-value-passed-to-putifabsent-reused-rv-return-value-of-putifabsent-ignored)

<a id="spotbugs-sa-field-double-assignment"></a>

### `spotbugs/SA_FIELD_DOUBLE_ASSIGNMENT`

A SpotBugs dodgy code pattern, `SA_FIELD_DOUBLE_ASSIGNMENT`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the first assignment to the field, or assign the other field that was meant.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_FIELD_DOUBLE_ASSIGNMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-double-assignment-of-field-sa-field-double-assignment)

<a id="spotbugs-sa-field-self-assignment"></a>

### `spotbugs/SA_FIELD_SELF_ASSIGNMENT`

A SpotBugs correctness pattern, `SA_FIELD_SELF_ASSIGNMENT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the self-assignment, or assign the intended value to the field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_FIELD_SELF_ASSIGNMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-self-assignment-of-field-sa-field-self-assignment)

<a id="spotbugs-sa-field-self-comparison"></a>

### `spotbugs/SA_FIELD_SELF_COMPARISON`

A SpotBugs correctness pattern, `SA_FIELD_SELF_COMPARISON`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare the field with the other value you meant; comparing it with itself is constant.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_FIELD_SELF_COMPARISON","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-self-comparison-of-field-with-itself-sa-field-self-comparison)

<a id="spotbugs-sa-field-self-computation"></a>

### `spotbugs/SA_FIELD_SELF_COMPUTATION`

A SpotBugs correctness pattern, `SA_FIELD_SELF_COMPUTATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the self-computation (x & x, x - x) with the intended operands.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_FIELD_SELF_COMPUTATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-nonsensical-self-computation-involving-a-field-e-g-x-x-sa-field-self-computation)

<a id="spotbugs-sa-local-double-assignment"></a>

### `spotbugs/SA_LOCAL_DOUBLE_ASSIGNMENT`

A SpotBugs dodgy code pattern, `SA_LOCAL_DOUBLE_ASSIGNMENT`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Keep a single assignment of the local and delete the repeated one.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_LOCAL_DOUBLE_ASSIGNMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-double-assignment-of-local-variable-sa-local-double-assignment)

<a id="spotbugs-sa-local-self-assignment"></a>

### `spotbugs/SA_LOCAL_SELF_ASSIGNMENT`

A SpotBugs dodgy code pattern, `SA_LOCAL_SELF_ASSIGNMENT`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove x = x, or assign from the variable that was meant; a self-assignment does nothing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_LOCAL_SELF_ASSIGNMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-self-assignment-of-local-variable-sa-local-self-assignment)

<a id="spotbugs-sa-local-self-assignment-instead-of-field"></a>

### `spotbugs/SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD`

A SpotBugs correctness pattern, `SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Write this.name = name so the parameter is stored in the field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_LOCAL_SELF_ASSIGNMENT_INSTEAD_OF_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-self-assignment-of-local-rather-than-assignment-to-field-sa-local-self-assignment-instead-of-field)

<a id="spotbugs-sa-local-self-comparison"></a>

### `spotbugs/SA_LOCAL_SELF_COMPARISON`

A SpotBugs correctness pattern, `SA_LOCAL_SELF_COMPARISON`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare with the other value you meant; comparing a local with itself is constant. Use Double.isNaN for NaN.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_LOCAL_SELF_COMPARISON","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-self-comparison-of-value-with-itself-sa-local-self-comparison)

<a id="spotbugs-sa-local-self-computation"></a>

### `spotbugs/SA_LOCAL_SELF_COMPUTATION`

A SpotBugs correctness pattern, `SA_LOCAL_SELF_COMPUTATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the self-computation (x & x, x - x) with the intended operands.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SA_LOCAL_SELF_COMPUTATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sa-nonsensical-self-computation-involving-a-variable-e-g-x-x-sa-local-self-computation)

<a id="spotbugs-sbsc-use-stringbuffer-concatenation"></a>

### `spotbugs/SBSC_USE_STRINGBUFFER_CONCATENATION`

A SpotBugs performance pattern, `SBSC_USE_STRINGBUFFER_CONCATENATION`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Append inside the loop to a StringBuilder and call toString() once after it, or use String.join or a Collectors.joining stream.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SBSC_USE_STRINGBUFFER_CONCATENATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sbsc-method-concatenates-strings-using-in-a-loop-sbsc-use-stringbuffer-concatenation)

<a id="spotbugs-sc-start-in-ctor"></a>

### `spotbugs/SC_START_IN_CTOR`

A SpotBugs multithreaded correctness pattern, `SC_START_IN_CTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Move start() out of the constructor into a start() method or static factory called after construction.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SC_START_IN_CTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sc-constructor-invokes-thread-start-sc-start-in-ctor)

<a id="spotbugs-se-bad-field"></a>

### `spotbugs/SE_BAD_FIELD`

A SpotBugs bad practice pattern, `SE_BAD_FIELD`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the field a Serializable type (an id, a String or a serializable record), or mark it transient and rebuild it in readObject.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_BAD_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-non-transient-non-serializable-instance-field-in-serializable-class-se-bad-field)

<a id="spotbugs-se-bad-field-inner-class"></a>

### `spotbugs/SE_BAD_FIELD_INNER_CLASS`

A SpotBugs bad practice pattern, `SE_BAD_FIELD_INNER_CLASS`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the inner class a static nested class, so it does not hold a non-serializable outer instance.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_BAD_FIELD_INNER_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-non-serializable-class-has-a-serializable-inner-class-se-bad-field-inner-class)

<a id="spotbugs-se-bad-field-store"></a>

### `spotbugs/SE_BAD_FIELD_STORE`

A SpotBugs bad practice pattern, `SE_BAD_FIELD_STORE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Store a Serializable value (an id, a String or a serializable record) in the field, or mark it transient and rebuild it in readObject.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_BAD_FIELD_STORE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-non-serializable-value-stored-into-instance-field-of-a-serializable-class-se-bad-field-store)

<a id="spotbugs-se-comparator-should-be-serializable"></a>

### `spotbugs/SE_COMPARATOR_SHOULD_BE_SERIALIZABLE`

A SpotBugs bad practice pattern, `SE_COMPARATOR_SHOULD_BE_SERIALIZABLE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Build the comparator with Comparator.comparing(Foo::key) instead of a Comparator class, or add implements Serializable if a serialized collection holds it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_COMPARATOR_SHOULD_BE_SERIALIZABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-comparator-doesn-t-implement-serializable-se-comparator-should-be-serializable)

<a id="spotbugs-se-inner-class"></a>

### `spotbugs/SE_INNER_CLASS`

A SpotBugs bad practice pattern, `SE_INNER_CLASS`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the serializable inner class static, so it does not capture the outer instance.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_INNER_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-serializable-inner-class-se-inner-class)

<a id="spotbugs-se-method-must-be-private"></a>

### `spotbugs/SE_METHOD_MUST_BE_PRIVATE`

A SpotBugs correctness pattern, `SE_METHOD_MUST_BE_PRIVATE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare writeObject, readObject, readObjectNoData as private so serialization calls them.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_METHOD_MUST_BE_PRIVATE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-method-must-be-private-in-order-for-serialization-to-work-se-method-must-be-private)

<a id="spotbugs-se-no-serialversionid"></a>

### `spotbugs/SE_NO_SERIALVERSIONID`

A SpotBugs bad practice pattern, `SE_NO_SERIALVERSIONID`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add private static final long serialVersionUID = 1L; or stop implementing Serializable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_NO_SERIALVERSIONID","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#snvi-class-is-serializable-but-doesn-t-define-serialversionuid-se-no-serialversionid)

<a id="spotbugs-se-no-suitable-constructor"></a>

### `spotbugs/SE_NO_SUITABLE_CONSTRUCTOR`

A SpotBugs bad practice pattern, `SE_NO_SUITABLE_CONSTRUCTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Give the first non-serializable superclass an accessible no-argument constructor, or make that superclass serializable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_NO_SUITABLE_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-class-is-serializable-but-its-superclass-doesn-t-define-a-void-constructor-se-no-suitable-constructor)

<a id="spotbugs-se-no-suitable-constructor-for-externalization"></a>

### `spotbugs/SE_NO_SUITABLE_CONSTRUCTOR_FOR_EXTERNALIZATION`

A SpotBugs bad practice pattern, `SE_NO_SUITABLE_CONSTRUCTOR_FOR_EXTERNALIZATION`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add a public no-argument constructor to the Externalizable class.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_NO_SUITABLE_CONSTRUCTOR_FOR_EXTERNALIZATION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-class-is-externalizable-but-doesn-t-define-a-void-constructor-se-no-suitable-constructor-for-externalization)

<a id="spotbugs-se-nonfinal-serialversionid"></a>

### `spotbugs/SE_NONFINAL_SERIALVERSIONID`

A SpotBugs bad practice pattern, `SE_NONFINAL_SERIALVERSIONID`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare it exactly as: private static final long serialVersionUID = 1L;
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_NONFINAL_SERIALVERSIONID","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-serialversionuid-isn-t-final-se-nonfinal-serialversionid)

<a id="spotbugs-se-nonlong-serialversionid"></a>

### `spotbugs/SE_NONLONG_SERIALVERSIONID`

A SpotBugs bad practice pattern, `SE_NONLONG_SERIALVERSIONID`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare it exactly as: private static final long serialVersionUID = 1L;
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_NONLONG_SERIALVERSIONID","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-serialversionuid-isn-t-long-se-nonlong-serialversionid)

<a id="spotbugs-se-nonstatic-serialversionid"></a>

### `spotbugs/SE_NONSTATIC_SERIALVERSIONID`

A SpotBugs bad practice pattern, `SE_NONSTATIC_SERIALVERSIONID`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare it exactly as: private static final long serialVersionUID = 1L;
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_NONSTATIC_SERIALVERSIONID","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-serialversionuid-isn-t-static-se-nonstatic-serialversionid)

<a id="spotbugs-se-prevent-ext-obj-overwrite"></a>

### `spotbugs/SE_PREVENT_EXT_OBJ_OVERWRITE`

A SpotBugs bad practice pattern, `SE_PREVENT_EXT_OBJ_OVERWRITE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard readExternal with a private initialized flag that is set once, or stop using Externalizable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_PREVENT_EXT_OBJ_OVERWRITE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-prevent-overwriting-of-externalizable-objects-se-prevent-ext-obj-overwrite)

<a id="spotbugs-se-private-read-resolve-not-inherited"></a>

### `spotbugs/SE_PRIVATE_READ_RESOLVE_NOT_INHERITED`

A SpotBugs dodgy code pattern, `SE_PRIVATE_READ_RESOLVE_NOT_INHERITED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make readResolve protected so subclasses inherit it, or make the class final.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_PRIVATE_READ_RESOLVE_NOT_INHERITED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-private-readresolve-method-not-inherited-by-subclasses-se-private-read-resolve-not-inherited)

<a id="spotbugs-se-read-resolve-is-static"></a>

### `spotbugs/SE_READ_RESOLVE_IS_STATIC`

A SpotBugs correctness pattern, `SE_READ_RESOLVE_IS_STATIC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make readResolve an instance method (no static) so serialization calls it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_READ_RESOLVE_IS_STATIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-the-readresolve-method-must-not-be-declared-as-a-static-method-se-read-resolve-is-static)

<a id="spotbugs-se-read-resolve-must-return-object"></a>

### `spotbugs/SE_READ_RESOLVE_MUST_RETURN_OBJECT`

A SpotBugs bad practice pattern, `SE_READ_RESOLVE_MUST_RETURN_OBJECT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare readResolve as returning Object, with throws ObjectStreamException if needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_READ_RESOLVE_MUST_RETURN_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-the-readresolve-method-must-be-declared-with-a-return-type-of-object-se-read-resolve-must-return-object)

<a id="spotbugs-se-transient-field-not-restored"></a>

### `spotbugs/SE_TRANSIENT_FIELD_NOT_RESTORED`

A SpotBugs bad practice pattern, `SE_TRANSIENT_FIELD_NOT_RESTORED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Restore the transient field in readObject or readResolve, or make it a non-transient serializable field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_TRANSIENT_FIELD_NOT_RESTORED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-transient-field-that-isn-t-set-by-deserialization-se-transient-field-not-restored)

<a id="spotbugs-se-transient-field-of-nonserializable-class"></a>

### `spotbugs/SE_TRANSIENT_FIELD_OF_NONSERIALIZABLE_CLASS`

A SpotBugs dodgy code pattern, `SE_TRANSIENT_FIELD_OF_NONSERIALIZABLE_CLASS`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove transient from the field, or make the class Serializable; transient has no effect in a class that is not serialized.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SE_TRANSIENT_FIELD_OF_NONSERIALIZABLE_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#se-transient-field-of-class-that-isn-t-serializable-se-transient-field-of-nonserializable-class)

<a id="spotbugs-sf-dead-store-due-to-switch-fallthrough"></a>

### `spotbugs/SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH`

A SpotBugs correctness pattern, `SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use a switch expression with arrow cases, or end each case with break or return, so values are not overwritten.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sf-dead-store-due-to-switch-statement-fall-through-sf-dead-store-due-to-switch-fallthrough)

<a id="spotbugs-sf-dead-store-due-to-switch-fallthrough-to-throw"></a>

### `spotbugs/SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH_TO_THROW`

A SpotBugs correctness pattern, `SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH_TO_THROW`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** End the case with break or return before the next case, or use arrow cases in a switch expression.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SF_DEAD_STORE_DUE_TO_SWITCH_FALLTHROUGH_TO_THROW","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sf-dead-store-due-to-switch-statement-fall-through-to-throw-sf-dead-store-due-to-switch-fallthrough-to-throw)

<a id="spotbugs-sf-switch-fallthrough"></a>

### `spotbugs/SF_SWITCH_FALLTHROUGH`

A SpotBugs dodgy code pattern, `SF_SWITCH_FALLTHROUGH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** End every case with break, return or throw, or use arrow-form cases, which never fall through.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SF_SWITCH_FALLTHROUGH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sf-switch-statement-found-where-one-case-falls-through-to-the-next-case-sf-switch-fallthrough)

<a id="spotbugs-sf-switch-no-default"></a>

### `spotbugs/SF_SWITCH_NO_DEFAULT`

A SpotBugs dodgy code pattern, `SF_SWITCH_NO_DEFAULT`.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add a default branch, or use an exhaustive switch expression over an enum or sealed type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SF_SWITCH_NO_DEFAULT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sf-switch-statement-found-where-default-case-is-missing-sf-switch-no-default)

<a id="spotbugs-si-instance-before-finals-assigned"></a>

### `spotbugs/SI_INSTANCE_BEFORE_FINALS_ASSIGNED`

A SpotBugs bad practice pattern, `SI_INSTANCE_BEFORE_FINALS_ASSIGNED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the instance field after every other static final field, or use a lazy holder class to create the instance.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SI_INSTANCE_BEFORE_FINALS_ASSIGNED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#si-static-initializer-creates-instance-before-all-static-final-fields-assigned-si-instance-before-finals-assigned)

<a id="spotbugs-sic-inner-should-be-static"></a>

### `spotbugs/SIC_INNER_SHOULD_BE_STATIC`

A SpotBugs performance pattern, `SIC_INNER_SHOULD_BE_STATIC`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the nested class static, since it never uses the outer instance; make it a record if it only holds data.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SIC_INNER_SHOULD_BE_STATIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sic-should-be-a-static-inner-class-sic-inner-should-be-static)

<a id="spotbugs-sic-inner-should-be-static-anon"></a>

### `spotbugs/SIC_INNER_SHOULD_BE_STATIC_ANON`

A SpotBugs performance pattern, `SIC_INNER_SHOULD_BE_STATIC_ANON`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the anonymous class with a lambda or a static nested class that does not capture the outer instance.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SIC_INNER_SHOULD_BE_STATIC_ANON","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sic-could-be-refactored-into-a-named-static-inner-class-sic-inner-should-be-static-anon)

<a id="spotbugs-sic-inner-should-be-static-needs-this"></a>

### `spotbugs/SIC_INNER_SHOULD_BE_STATIC_NEEDS_THIS`

A SpotBugs performance pattern, `SIC_INNER_SHOULD_BE_STATIC_NEEDS_THIS`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the nested class static and pass the outer instance in through its constructor.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SIC_INNER_SHOULD_BE_STATIC_NEEDS_THIS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sic-could-be-refactored-into-a-static-inner-class-sic-inner-should-be-static-needs-this)

<a id="spotbugs-sic-threadlocal-deadly-embrace"></a>

### `spotbugs/SIC_THREADLOCAL_DEADLY_EMBRACE`

A SpotBugs correctness pattern, `SIC_THREADLOCAL_DEADLY_EMBRACE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the inner class a static nested class so it does not hold the outer instance.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SIC_THREADLOCAL_DEADLY_EMBRACE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sic-deadly-embrace-of-non-static-inner-class-and-thread-local-sic-threadlocal-deadly-embrace)

<a id="spotbugs-sing-singleton-getter-not-synchronized"></a>

### `spotbugs/SING_SINGLETON_GETTER_NOT_SYNCHRONIZED`

A SpotBugs correctness pattern, `SING_SINGLETON_GETTER_NOT_SYNCHRONIZED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use a single-element enum, or an eager private static final instance, instead of lazy unsynchronized creation.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SING_SINGLETON_GETTER_NOT_SYNCHRONIZED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sing-instance-getter-method-of-class-using-singleton-design-pattern-is-not-synchronized-sing-singleton-getter-not-synchronized)

<a id="spotbugs-sing-singleton-has-nonprivate-constructor"></a>

### `spotbugs/SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR`

A SpotBugs correctness pattern, `SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the singleton's constructor private, or use a single-element enum.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SING_SINGLETON_HAS_NONPRIVATE_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sing-class-using-singleton-design-pattern-has-non-private-constructor-sing-singleton-has-nonprivate-constructor)

<a id="spotbugs-sing-singleton-implements-clone-method"></a>

### `spotbugs/SING_SINGLETON_IMPLEMENTS_CLONE_METHOD`

A SpotBugs correctness pattern, `SING_SINGLETON_IMPLEMENTS_CLONE_METHOD`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete clone from the singleton, or make it throw CloneNotSupportedException; a single-element enum avoids it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SING_SINGLETON_IMPLEMENTS_CLONE_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sing-class-using-singleton-design-pattern-implements-clone-method-without-being-an-unconditional-clonenotsupportedexception-thrower-sing-singleton-implements-clone-method)

<a id="spotbugs-sing-singleton-implements-cloneable"></a>

### `spotbugs/SING_SINGLETON_IMPLEMENTS_CLONEABLE`

A SpotBugs correctness pattern, `SING_SINGLETON_IMPLEMENTS_CLONEABLE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove Cloneable from the singleton; use a single-element enum.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SING_SINGLETON_IMPLEMENTS_CLONEABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sing-class-using-singleton-design-pattern-directly-implements-cloneable-interface-sing-singleton-implements-cloneable)

<a id="spotbugs-sing-singleton-implements-serializable"></a>

### `spotbugs/SING_SINGLETON_IMPLEMENTS_SERIALIZABLE`

A SpotBugs correctness pattern, `SING_SINGLETON_IMPLEMENTS_SERIALIZABLE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the singleton a single-element enum, or stop implementing Serializable; a readResolve method does not clear this finding.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SING_SINGLETON_IMPLEMENTS_SERIALIZABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sing-class-using-singleton-design-pattern-directly-or-indirectly-implements-serializable-interface-sing-singleton-implements-serializable)

<a id="spotbugs-sing-singleton-indirectly-implements-cloneable"></a>

### `spotbugs/SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE`

A SpotBugs correctness pattern, `SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Do not inherit Cloneable in a singleton; use a single-element enum or override clone to throw.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SING_SINGLETON_INDIRECTLY_IMPLEMENTS_CLONEABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sing-class-using-singleton-design-pattern-indirectly-implements-cloneable-interface-sing-singleton-indirectly-implements-cloneable)

<a id="spotbugs-sio-superfluous-instanceof"></a>

### `spotbugs/SIO_SUPERFLUOUS_INSTANCEOF`

A SpotBugs correctness pattern, `SIO_SUPERFLUOUS_INSTANCEOF`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the instanceof test; the static type already guarantees it, so it is always true.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SIO_SUPERFLUOUS_INSTANCEOF","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sio-unnecessary-type-check-done-using-instanceof-operator-sio-superfluous-instanceof)

<a id="spotbugs-skipped-class-too-big"></a>

### `spotbugs/SKIPPED_CLASS_TOO_BIG`

A SpotBugs experimental pattern, `SKIPPED_CLASS_TOO_BIG`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Split the class into smaller classes so analysis can cover all of it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SKIPPED_CLASS_TOO_BIG","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#skipped-class-too-big-for-analysis-skipped-class-too-big)

<a id="spotbugs-sp-spin-on-field"></a>

### `spotbugs/SP_SPIN_ON_FIELD`

A SpotBugs multithreaded correctness pattern, `SP_SPIN_ON_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Wait with a CountDownLatch, a Condition or wait and notify instead of polling a field in a loop.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SP_SPIN_ON_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sp-method-spins-on-field-sp-spin-on-field)

<a id="spotbugs-sql-bad-prepared-statement-access"></a>

### `spotbugs/SQL_BAD_PREPARED_STATEMENT_ACCESS`

A SpotBugs correctness pattern, `SQL_BAD_PREPARED_STATEMENT_ACCESS`.

- **Labels:** bug, persistence
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Set parameters from index 1, setString(1, value); JDBC indexes start at 1, not 0.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SQL_BAD_PREPARED_STATEMENT_ACCESS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sql-method-attempts-to-access-a-prepared-statement-parameter-with-index-0-sql-bad-prepared-statement-access)

<a id="spotbugs-sql-bad-resultset-access"></a>

### `spotbugs/SQL_BAD_RESULTSET_ACCESS`

A SpotBugs correctness pattern, `SQL_BAD_RESULTSET_ACCESS`.

- **Labels:** bug, persistence
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Read columns from index 1, rs.getString(1), or by column name; JDBC indexes start at 1.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SQL_BAD_RESULTSET_ACCESS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sql-method-attempts-to-access-a-result-set-field-with-index-0-sql-bad-resultset-access)

<a id="spotbugs-sql-nonconstant-string-passed-to-execute"></a>

### `spotbugs/SQL_NONCONSTANT_STRING_PASSED_TO_EXECUTE`

A SpotBugs security pattern, `SQL_NONCONSTANT_STRING_PASSED_TO_EXECUTE`.

- **Labels:** security, persistence
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use a PreparedStatement with a constant SQL string and ? placeholders, and bind the values with setString and setInt.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SQL_NONCONSTANT_STRING_PASSED_TO_EXECUTE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sql-nonconstant-string-passed-to-execute-or-addbatch-method-on-an-sql-statement-sql-nonconstant-string-passed-to-execute)

<a id="spotbugs-sql-prepared-statement-generated-from-nonconstant-string"></a>

### `spotbugs/SQL_PREPARED_STATEMENT_GENERATED_FROM_NONCONSTANT_STRING`

A SpotBugs security pattern, `SQL_PREPARED_STATEMENT_GENERATED_FROM_NONCONSTANT_STRING`.

- **Labels:** security, persistence
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use a constant SQL string with ? placeholders and bind the values; build only placeholders or allowlisted identifiers, never user text, into the SQL.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SQL_PREPARED_STATEMENT_GENERATED_FROM_NONCONSTANT_STRING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sql-a-prepared-statement-is-generated-from-a-nonconstant-string-sql-prepared-statement-generated-from-nonconstant-string)

<a id="spotbugs-sr-not-checked"></a>

### `spotbugs/SR_NOT_CHECKED`

A SpotBugs bad practice pattern, `SR_NOT_CHECKED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Check the number of bytes returned by skip, or use skipNBytes, so a short skip is handled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SR_NOT_CHECKED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#rr-method-ignores-results-of-inputstream-skip-sr-not-checked)

<a id="spotbugs-ss-should-be-static"></a>

### `spotbugs/SS_SHOULD_BE_STATIC`

A SpotBugs performance pattern, `SS_SHOULD_BE_STATIC`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the final field with a constant initializer as static final.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SS_SHOULD_BE_STATIC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ss-unread-field-should-this-field-be-static-ss-should-be-static)

<a id="spotbugs-ssd-do-not-use-instance-lock-on-shared-static-data"></a>

### `spotbugs/SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA`

A SpotBugs multithreaded correctness pattern, `SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Guard the static data with a private static final lock Object, not an instance lock or a synchronized instance method.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SSD_DO_NOT_USE_INSTANCE_LOCK_ON_SHARED_STATIC_DATA","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ssd-instance-level-lock-was-used-on-a-shared-static-data-ssd-do-not-use-instance-lock-on-shared-static-data)

<a id="spotbugs-st-write-to-static-from-instance-method"></a>

### `spotbugs/ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD`

A SpotBugs dodgy code pattern, `ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Keep the state in an instance field, or move the write to a static method that guards it with a lock or an Atomic type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/ST_WRITE_TO_STATIC_FROM_INSTANCE_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#st-write-to-static-field-from-instance-method-st-write-to-static-from-instance-method)

<a id="spotbugs-stcal-invoke-on-static-calendar-instance"></a>

### `spotbugs/STCAL_INVOKE_ON_STATIC_CALENDAR_INSTANCE`

A SpotBugs multithreaded correctness pattern, `STCAL_INVOKE_ON_STATIC_CALENDAR_INSTANCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use java.time types (LocalDate, ZonedDateTime) instead of calling a shared static Calendar.
- **Exception:** If this is intended, add `{"rule":"spotbugs/STCAL_INVOKE_ON_STATIC_CALENDAR_INSTANCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#stcal-call-to-static-calendar-stcal-invoke-on-static-calendar-instance)

<a id="spotbugs-stcal-invoke-on-static-date-format-instance"></a>

### `spotbugs/STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE`

A SpotBugs multithreaded correctness pattern, `STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Format with a static final DateTimeFormatter, which is thread-safe, instead of a shared DateFormat.
- **Exception:** If this is intended, add `{"rule":"spotbugs/STCAL_INVOKE_ON_STATIC_DATE_FORMAT_INSTANCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#stcal-call-to-static-dateformat-stcal-invoke-on-static-date-format-instance)

<a id="spotbugs-stcal-static-calendar-instance"></a>

### `spotbugs/STCAL_STATIC_CALENDAR_INSTANCE`

A SpotBugs multithreaded correctness pattern, `STCAL_STATIC_CALENDAR_INSTANCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the static Calendar with java.time types (Instant, LocalDate, ZonedDateTime), which are immutable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/STCAL_STATIC_CALENDAR_INSTANCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#stcal-static-calendar-field-stcal-static-calendar-instance)

<a id="spotbugs-stcal-static-simple-date-format-instance"></a>

### `spotbugs/STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE`

A SpotBugs multithreaded correctness pattern, `STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the static SimpleDateFormat with a static final DateTimeFormatter, which is thread-safe.
- **Exception:** If this is intended, add `{"rule":"spotbugs/STCAL_STATIC_SIMPLE_DATE_FORMAT_INSTANCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#stcal-static-dateformat-stcal-static-simple-date-format-instance)

<a id="spotbugs-sti-interrupted-on-currentthread"></a>

### `spotbugs/STI_INTERRUPTED_ON_CURRENTTHREAD`

A SpotBugs correctness pattern, `STI_INTERRUPTED_ON_CURRENTTHREAD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call the static Thread.interrupted() directly, or Thread.currentThread().isInterrupted() to read without clearing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/STI_INTERRUPTED_ON_CURRENTTHREAD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sti-unneeded-use-of-currentthread-call-to-call-interrupted-sti-interrupted-on-currentthread)

<a id="spotbugs-sti-interrupted-on-unknownthread"></a>

### `spotbugs/STI_INTERRUPTED_ON_UNKNOWNTHREAD`

A SpotBugs correctness pattern, `STI_INTERRUPTED_ON_UNKNOWNTHREAD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use thread.isInterrupted() to read another thread's flag; interrupted() always checks the current thread and clears the flag.
- **Exception:** If this is intended, add `{"rule":"spotbugs/STI_INTERRUPTED_ON_UNKNOWNTHREAD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sti-static-thread-interrupted-method-invoked-on-thread-instance-sti-interrupted-on-unknownthread)

<a id="spotbugs-sw-swing-methods-invoked-in-swing-thread"></a>

### `spotbugs/SW_SWING_METHODS_INVOKED_IN_SWING_THREAD`

A SpotBugs bad practice pattern, `SW_SWING_METHODS_INVOKED_IN_SWING_THREAD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Build and show Swing components inside SwingUtilities.invokeLater.
- **Exception:** If this is intended, add `{"rule":"spotbugs/SW_SWING_METHODS_INVOKED_IN_SWING_THREAD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#sw-certain-swing-methods-need-to-be-invoked-in-swing-thread-sw-swing-methods-invoked-in-swing-thread)

<a id="spotbugs-swl-sleep-with-lock-held"></a>

### `spotbugs/SWL_SLEEP_WITH_LOCK_HELD`

A SpotBugs multithreaded correctness pattern, `SWL_SLEEP_WITH_LOCK_HELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Release the lock before Thread.sleep, or wait with a timeout on a Condition (await(time, unit)).
- **Exception:** If this is intended, add `{"rule":"spotbugs/SWL_SLEEP_WITH_LOCK_HELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#swl-method-calls-thread-sleep-with-a-lock-held-swl-sleep-with-lock-held)

<a id="spotbugs-testing"></a>

### `spotbugs/TESTING`

A SpotBugs experimental pattern, `TESTING`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is a SpotBugs self-test pattern, which only appears when a testing detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TESTING","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#test-testing-testing)

<a id="spotbugs-testing1"></a>

### `spotbugs/TESTING1`

A SpotBugs experimental pattern, `TESTING1`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is a SpotBugs self-test pattern, which only appears when a testing detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TESTING1","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#test-testing-1-testing1)

<a id="spotbugs-testing2"></a>

### `spotbugs/TESTING2`

A SpotBugs experimental pattern, `TESTING2`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is a SpotBugs self-test pattern, which only appears when a testing detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TESTING2","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#test-testing-2-testing2)

<a id="spotbugs-testing3"></a>

### `spotbugs/TESTING3`

A SpotBugs experimental pattern, `TESTING3`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Nothing is wrong in the code: this is a SpotBugs self-test pattern, which only appears when a testing detector is enabled.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TESTING3","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#test-testing-3-testing3)

<a id="spotbugs-throws-method-throws-clause-basic-exception"></a>

### `spotbugs/THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION`

A SpotBugs bad practice pattern, `THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the specific checked exception the method throws, such as IOException, not Exception.
- **Exception:** If this is intended, add `{"rule":"spotbugs/THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#throws-method-lists-exception-in-its-throws-clause-but-it-could-be-more-specific-throws-method-throws-clause-basic-exception)

<a id="spotbugs-throws-method-throws-clause-throwable"></a>

### `spotbugs/THROWS_METHOD_THROWS_CLAUSE_THROWABLE`

A SpotBugs bad practice pattern, `THROWS_METHOD_THROWS_CLAUSE_THROWABLE`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Declare the specific checked exception the method throws, such as IOException, not Throwable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/THROWS_METHOD_THROWS_CLAUSE_THROWABLE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#throws-method-lists-throwable-in-its-throws-clause-but-it-could-be-more-specific-throws-method-throws-clause-throwable)

<a id="spotbugs-throws-method-throws-runtimeexception"></a>

### `spotbugs/THROWS_METHOD_THROWS_RUNTIMEEXCEPTION`

A SpotBugs bad practice pattern, `THROWS_METHOD_THROWS_RUNTIMEEXCEPTION`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Throw a specific type instead of new RuntimeException(...): IllegalStateException, IllegalArgumentException, UncheckedIOException or a domain exception.
- **Exception:** If this is intended, add `{"rule":"spotbugs/THROWS_METHOD_THROWS_RUNTIMEEXCEPTION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#throws-method-intentionally-throws-runtimeexception-throws-method-throws-runtimeexception)

<a id="spotbugs-tlw-two-lock-wait"></a>

### `spotbugs/TLW_TWO_LOCK_WAIT`

A SpotBugs multithreaded correctness pattern, `TLW_TWO_LOCK_WAIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Wait while holding only the monitor you wait on; release the outer lock first, or use one lock.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TLW_TWO_LOCK_WAIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tlw-wait-with-two-locks-held-tlw-two-lock-wait)

<a id="spotbugs-tq-always-value-used-where-never-required"></a>

### `spotbugs/TQ_ALWAYS_VALUE_USED_WHERE_NEVER_REQUIRED`

A SpotBugs correctness pattern, `TQ_ALWAYS_VALUE_USED_WHERE_NEVER_REQUIRED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a value that does not carry the qualifier, or fix the qualifier annotation on the parameter or field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_ALWAYS_VALUE_USED_WHERE_NEVER_REQUIRED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-annotated-as-carrying-a-type-qualifier-used-where-a-value-that-must-not-carry-that-qualifier-is-required-tq-always-value-used-where-never-required)

<a id="spotbugs-tq-comparing-values-with-incompatible-type-qualifiers"></a>

### `spotbugs/TQ_COMPARING_VALUES_WITH_INCOMPATIBLE_TYPE_QUALIFIERS`

A SpotBugs correctness pattern, `TQ_COMPARING_VALUES_WITH_INCOMPATIBLE_TYPE_QUALIFIERS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Compare values with the same type qualifier, or fix the annotations; the two sides can never be equal.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_COMPARING_VALUES_WITH_INCOMPATIBLE_TYPE_QUALIFIERS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-comparing-values-with-incompatible-type-qualifiers-tq-comparing-values-with-incompatible-type-qualifiers)

<a id="spotbugs-tq-explicit-unknown-source-value-reaches-always-sink"></a>

### `spotbugs/TQ_EXPLICIT_UNKNOWN_SOURCE_VALUE_REACHES_ALWAYS_SINK`

A SpotBugs dodgy code pattern, `TQ_EXPLICIT_UNKNOWN_SOURCE_VALUE_REACHES_ALWAYS_SINK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the unknown-source annotation from the value, or make the source carry the qualifier the sink requires.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_EXPLICIT_UNKNOWN_SOURCE_VALUE_REACHES_ALWAYS_SINK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-required-to-have-type-qualifier-but-marked-as-unknown-tq-explicit-unknown-source-value-reaches-always-sink)

<a id="spotbugs-tq-explicit-unknown-source-value-reaches-never-sink"></a>

### `spotbugs/TQ_EXPLICIT_UNKNOWN_SOURCE_VALUE_REACHES_NEVER_SINK`

A SpotBugs dodgy code pattern, `TQ_EXPLICIT_UNKNOWN_SOURCE_VALUE_REACHES_NEVER_SINK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the unknown-source annotation from the value, or make the source guarantee it lacks the forbidden qualifier.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_EXPLICIT_UNKNOWN_SOURCE_VALUE_REACHES_NEVER_SINK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-required-to-not-have-type-qualifier-but-marked-as-unknown-tq-explicit-unknown-source-value-reaches-never-sink)

<a id="spotbugs-tq-maybe-source-value-reaches-always-sink"></a>

### `spotbugs/TQ_MAYBE_SOURCE_VALUE_REACHES_ALWAYS_SINK`

A SpotBugs correctness pattern, `TQ_MAYBE_SOURCE_VALUE_REACHES_ALWAYS_SINK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the source always carry the qualifier, or validate the value before it reaches the annotated parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_MAYBE_SOURCE_VALUE_REACHES_ALWAYS_SINK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-that-might-not-carry-a-type-qualifier-is-always-used-in-a-way-requires-that-type-qualifier-tq-maybe-source-value-reaches-always-sink)

<a id="spotbugs-tq-maybe-source-value-reaches-never-sink"></a>

### `spotbugs/TQ_MAYBE_SOURCE_VALUE_REACHES_NEVER_SINK`

A SpotBugs correctness pattern, `TQ_MAYBE_SOURCE_VALUE_REACHES_NEVER_SINK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make sure the value never carries the qualifier before it reaches the annotated parameter, or fix the annotations.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_MAYBE_SOURCE_VALUE_REACHES_NEVER_SINK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-that-might-carry-a-type-qualifier-is-always-used-in-a-way-prohibits-it-from-having-that-type-qualifier-tq-maybe-source-value-reaches-never-sink)

<a id="spotbugs-tq-never-value-used-where-always-required"></a>

### `spotbugs/TQ_NEVER_VALUE_USED_WHERE_ALWAYS_REQUIRED`

A SpotBugs correctness pattern, `TQ_NEVER_VALUE_USED_WHERE_ALWAYS_REQUIRED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a value that carries the required qualifier, or fix the annotations on the source or the parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_NEVER_VALUE_USED_WHERE_ALWAYS_REQUIRED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-annotated-as-never-carrying-a-type-qualifier-used-where-value-carrying-that-qualifier-is-required-tq-never-value-used-where-always-required)

<a id="spotbugs-tq-unknown-value-used-where-always-strictly-required"></a>

### `spotbugs/TQ_UNKNOWN_VALUE_USED_WHERE_ALWAYS_STRICTLY_REQUIRED`

A SpotBugs correctness pattern, `TQ_UNKNOWN_VALUE_USED_WHERE_ALWAYS_STRICTLY_REQUIRED`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a value from a source annotated with the required qualifier, or convert it through a method that returns the annotated type.
- **Exception:** If this is intended, add `{"rule":"spotbugs/TQ_UNKNOWN_VALUE_USED_WHERE_ALWAYS_STRICTLY_REQUIRED","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#tq-value-without-a-type-qualifier-used-where-a-value-is-required-to-have-that-qualifier-tq-unknown-value-used-where-always-strictly-required)

<a id="spotbugs-uc-useless-condition"></a>

### `spotbugs/UC_USELESS_CONDITION`

A SpotBugs dodgy code pattern, `UC_USELESS_CONDITION`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the condition that the known value range makes always true or false, or test the right variable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UC_USELESS_CONDITION","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uc-condition-has-no-effect-uc-useless-condition)

<a id="spotbugs-uc-useless-condition-type"></a>

### `spotbugs/UC_USELESS_CONDITION_TYPE`

A SpotBugs dodgy code pattern, `UC_USELESS_CONDITION_TYPE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the comparison that the variable's type already decides, or compare against the intended variable.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UC_USELESS_CONDITION_TYPE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uc-condition-has-no-effect-due-to-the-variable-type-uc-useless-condition-type)

<a id="spotbugs-uc-useless-object"></a>

### `spotbugs/UC_USELESS_OBJECT`

A SpotBugs dodgy code pattern, `UC_USELESS_OBJECT`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the collection or object that is filled but never read, or return or use it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UC_USELESS_OBJECT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uc-useless-object-created-uc-useless-object)

<a id="spotbugs-uc-useless-object-stack"></a>

### `spotbugs/UC_USELESS_OBJECT_STACK`

A SpotBugs dodgy code pattern, `UC_USELESS_OBJECT_STACK`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the object that is only modified and never read, or use its result.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UC_USELESS_OBJECT_STACK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uc-useless-object-created-on-stack-uc-useless-object-stack)

<a id="spotbugs-uc-useless-void-method"></a>

### `spotbugs/UC_USELESS_VOID_METHOD`

A SpotBugs dodgy code pattern, `UC_USELESS_VOID_METHOD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the void method that does nothing, or give it the intended effect.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UC_USELESS_VOID_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uc-useless-non-empty-void-method-uc-useless-void-method)

<a id="spotbugs-ucf-useless-control-flow"></a>

### `spotbugs/UCF_USELESS_CONTROL_FLOW`

A SpotBugs dodgy code pattern, `UCF_USELESS_CONTROL_FLOW`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the if or loop with an empty body, or put the intended statements in it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UCF_USELESS_CONTROL_FLOW","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ucf-useless-control-flow-ucf-useless-control-flow)

<a id="spotbugs-ucf-useless-control-flow-next-line"></a>

### `spotbugs/UCF_USELESS_CONTROL_FLOW_NEXT_LINE`

A SpotBugs dodgy code pattern, `UCF_USELESS_CONTROL_FLOW_NEXT_LINE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove the stray semicolon after the condition, so the if guards the statement on the next line.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UCF_USELESS_CONTROL_FLOW_NEXT_LINE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ucf-useless-control-flow-to-next-line-ucf-useless-control-flow-next-line)

<a id="spotbugs-ug-sync-set-unsync-get"></a>

### `spotbugs/UG_SYNC_SET_UNSYNC_GET`

A SpotBugs multithreaded correctness pattern, `UG_SYNC_SET_UNSYNC_GET`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the getter synchronized too, or replace both with a volatile or atomic field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UG_SYNC_SET_UNSYNC_GET","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ug-unsynchronized-get-method-synchronized-set-method-ug-sync-set-unsync-get)

<a id="spotbugs-ui-inheritance-unsafe-getresource"></a>

### `spotbugs/UI_INHERITANCE_UNSAFE_GETRESOURCE`

A SpotBugs bad practice pattern, `UI_INHERITANCE_UNSAFE_GETRESOURCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call Foo.class.getResource(name) with the class literal instead of getClass().getResource(name).
- **Exception:** If this is intended, add `{"rule":"spotbugs/UI_INHERITANCE_UNSAFE_GETRESOURCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ui-usage-of-getresource-may-be-unsafe-if-class-is-extended-ui-inheritance-unsafe-getresource)

<a id="spotbugs-ul-unreleased-lock"></a>

### `spotbugs/UL_UNRELEASED_LOCK`

A SpotBugs multithreaded correctness pattern, `UL_UNRELEASED_LOCK`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call lock.lock() just before a try block and put unlock() in its finally.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UL_UNRELEASED_LOCK","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ul-method-does-not-release-lock-on-all-paths-ul-unreleased-lock)

<a id="spotbugs-ul-unreleased-lock-exception-path"></a>

### `spotbugs/UL_UNRELEASED_LOCK_EXCEPTION_PATH`

A SpotBugs multithreaded correctness pattern, `UL_UNRELEASED_LOCK_EXCEPTION_PATH`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Put unlock() in a finally block so every exception path releases the lock.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UL_UNRELEASED_LOCK_EXCEPTION_PATH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ul-method-does-not-release-lock-on-all-exception-paths-ul-unreleased-lock-exception-path)

<a id="spotbugs-um-unnecessary-math"></a>

### `spotbugs/UM_UNNECESSARY_MATH`

A SpotBugs performance pattern, `UM_UNNECESSARY_MATH`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Replace the Math call on a constant with its literal result.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UM_UNNECESSARY_MATH","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#um-method-calls-static-math-class-method-on-a-constant-value-um-unnecessary-math)

<a id="spotbugs-umac-uncallable-method-of-anonymous-class"></a>

### `spotbugs/UMAC_UNCALLABLE_METHOD_OF_ANONYMOUS_CLASS`

A SpotBugs correctness pattern, `UMAC_UNCALLABLE_METHOD_OF_ANONYMOUS_CLASS`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the unreachable method, or fix its name and signature so it overrides the supertype method; add @Override.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UMAC_UNCALLABLE_METHOD_OF_ANONYMOUS_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#umac-uncallable-method-defined-in-anonymous-class-umac-uncallable-method-of-anonymous-class)

<a id="spotbugs-unknown"></a>

### `spotbugs/UNKNOWN`

A SpotBugs experimental pattern, `UNKNOWN`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that an experimental SpotBugs detector reports, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** SpotBugs reported a pattern it has no description for; read the bug type in the report and fix or except it like any other finding.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UNKNOWN","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#test-unknown-bug-pattern-unknown)

<a id="spotbugs-upm-uncalled-private-method"></a>

### `spotbugs/UPM_UNCALLED_PRIVATE_METHOD`

A SpotBugs performance pattern, `UPM_UNCALLED_PRIVATE_METHOD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the private method that nothing calls.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UPM_UNCALLED_PRIVATE_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#upm-private-method-is-never-called-upm-uncalled-private-method)

<a id="spotbugs-ur-uninit-read"></a>

### `spotbugs/UR_UNINIT_READ`

A SpotBugs correctness pattern, `UR_UNINIT_READ`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field in the constructor before it is read, or make it final and set it from a parameter.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UR_UNINIT_READ","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ur-uninitialized-read-of-field-in-constructor-ur-uninit-read)

<a id="spotbugs-ur-uninit-read-called-from-super-constructor"></a>

### `spotbugs/UR_UNINIT_READ_CALLED_FROM_SUPER_CONSTRUCTOR`

A SpotBugs correctness pattern, `UR_UNINIT_READ_CALLED_FROM_SUPER_CONSTRUCTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Do not call overridable methods from a constructor; make the method final or private, or move the call to a factory.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UR_UNINIT_READ_CALLED_FROM_SUPER_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ur-uninitialized-read-of-field-method-called-from-constructor-of-superclass-ur-uninit-read-called-from-super-constructor)

<a id="spotbugs-urf-unread-field"></a>

### `spotbugs/URF_UNREAD_FIELD`

A SpotBugs performance pattern, `URF_UNREAD_FIELD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the field that is written but never read, or read it where the value is needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/URF_UNREAD_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#urf-unread-field-urf-unread-field)

<a id="spotbugs-urf-unread-public-or-protected-field"></a>

### `spotbugs/URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD`

A SpotBugs dodgy code pattern, `URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the field that is written but never read, or read it where the value is needed.
- **Exception:** If this is intended, add `{"rule":"spotbugs/URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#urf-unread-public-protected-field-urf-unread-public-or-protected-field)

<a id="spotbugs-us-useless-suppression-on-class"></a>

### `spotbugs/US_USELESS_SUPPRESSION_ON_CLASS`

A SpotBugs dodgy code pattern, `US_USELESS_SUPPRESSION_ON_CLASS`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the SuppressFBWarnings annotation on the class; it suppresses nothing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/US_USELESS_SUPPRESSION_ON_CLASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#us-useless-suppression-on-a-class-us-useless-suppression-on-class)

<a id="spotbugs-us-useless-suppression-on-field"></a>

### `spotbugs/US_USELESS_SUPPRESSION_ON_FIELD`

A SpotBugs dodgy code pattern, `US_USELESS_SUPPRESSION_ON_FIELD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the SuppressFBWarnings annotation on the field; it suppresses nothing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/US_USELESS_SUPPRESSION_ON_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#us-useless-suppression-on-a-field-us-useless-suppression-on-field)

<a id="spotbugs-us-useless-suppression-on-method"></a>

### `spotbugs/US_USELESS_SUPPRESSION_ON_METHOD`

A SpotBugs dodgy code pattern, `US_USELESS_SUPPRESSION_ON_METHOD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the SuppressFBWarnings annotation on the method; it suppresses nothing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/US_USELESS_SUPPRESSION_ON_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#us-useless-suppression-on-a-method-us-useless-suppression-on-method)

<a id="spotbugs-us-useless-suppression-on-method-parameter"></a>

### `spotbugs/US_USELESS_SUPPRESSION_ON_METHOD_PARAMETER`

A SpotBugs dodgy code pattern, `US_USELESS_SUPPRESSION_ON_METHOD_PARAMETER`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the SuppressFBWarnings annotation on the parameter; it suppresses nothing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/US_USELESS_SUPPRESSION_ON_METHOD_PARAMETER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#us-useless-suppression-on-a-method-parameter-us-useless-suppression-on-method-parameter)

<a id="spotbugs-us-useless-suppression-on-package"></a>

### `spotbugs/US_USELESS_SUPPRESSION_ON_PACKAGE`

A SpotBugs dodgy code pattern, `US_USELESS_SUPPRESSION_ON_PACKAGE`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the SuppressFBWarnings annotation on the package; it suppresses nothing.
- **Exception:** If this is intended, add `{"rule":"spotbugs/US_USELESS_SUPPRESSION_ON_PACKAGE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#us-useless-suppression-on-a-package-us-useless-suppression-on-package)

<a id="spotbugs-usc-potential-security-check-based-on-untrusted-source"></a>

### `spotbugs/USC_POTENTIAL_SECURITY_CHECK_BASED_ON_UNTRUSTED_SOURCE`

A SpotBugs malicious code vulnerability pattern, `USC_POTENTIAL_SECURITY_CHECK_BASED_ON_UNTRUSTED_SOURCE`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make a defensive copy of the untrusted value before the security check, then use only the copy afterward.
- **Exception:** If this is intended, add `{"rule":"spotbugs/USC_POTENTIAL_SECURITY_CHECK_BASED_ON_UNTRUSTED_SOURCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#usc-potential-security-check-based-on-untrusted-source-usc-potential-security-check-based-on-untrusted-source)

<a id="spotbugs-usm-useless-abstract-method"></a>

### `spotbugs/USM_USELESS_ABSTRACT_METHOD`

A SpotBugs dodgy code pattern, `USM_USELESS_ABSTRACT_METHOD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the abstract method; the implemented interface already declares it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/USM_USELESS_ABSTRACT_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#usm-abstract-method-is-already-defined-in-implemented-interface-usm-useless-abstract-method)

<a id="spotbugs-usm-useless-subclass-method"></a>

### `spotbugs/USM_USELESS_SUBCLASS_METHOD`

A SpotBugs dodgy code pattern, `USM_USELESS_SUBCLASS_METHOD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the override that only calls super with the same arguments.
- **Exception:** If this is intended, add `{"rule":"spotbugs/USM_USELESS_SUBCLASS_METHOD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#usm-method-superfluously-delegates-to-parent-class-method-usm-useless-subclass-method)

<a id="spotbugs-uuf-unused-field"></a>

### `spotbugs/UUF_UNUSED_FIELD`

A SpotBugs performance pattern, `UUF_UNUSED_FIELD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the field that is never used.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UUF_UNUSED_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uuf-unused-field-uuf-unused-field)

<a id="spotbugs-uuf-unused-public-or-protected-field"></a>

### `spotbugs/UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD`

A SpotBugs dodgy code pattern, `UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD`.

- **Labels:** simplification
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Delete the field that is never used, or make it private if only the class needs it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uuf-unused-public-or-protected-field-uuf-unused-public-or-protected-field)

<a id="spotbugs-uw-uncond-wait"></a>

### `spotbugs/UW_UNCOND_WAIT`

A SpotBugs multithreaded correctness pattern, `UW_UNCOND_WAIT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Test the condition under the lock and call wait only while it is false, inside a while loop.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UW_UNCOND_WAIT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uw-unconditional-wait-uw-uncond-wait)

<a id="spotbugs-uwf-field-not-initialized-in-constructor"></a>

### `spotbugs/UWF_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR`

A SpotBugs dodgy code pattern, `UWF_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field in every constructor and make it private final, so it is never null when dereferenced.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UWF_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uwf-field-not-initialized-in-constructor-but-dereferenced-without-null-check-uwf-field-not-initialized-in-constructor)

<a id="spotbugs-uwf-null-field"></a>

### `spotbugs/UWF_NULL_FIELD`

A SpotBugs correctness pattern, `UWF_NULL_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign a non-null value to the field somewhere, or delete the field; it is only ever null.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UWF_NULL_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uwf-field-only-ever-set-to-null-uwf-null-field)

<a id="spotbugs-uwf-unwritten-field"></a>

### `spotbugs/UWF_UNWRITTEN_FIELD`

A SpotBugs correctness pattern, `UWF_UNWRITTEN_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field somewhere, or delete it; reading a never-written field always yields null or zero.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UWF_UNWRITTEN_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uwf-unwritten-field-uwf-unwritten-field)

<a id="spotbugs-uwf-unwritten-public-or-protected-field"></a>

### `spotbugs/UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD`

A SpotBugs dodgy code pattern, `UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Assign the field in the constructor and make it private final, or remove it if nothing sets it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#uwf-unwritten-public-or-protected-field-uwf-unwritten-public-or-protected-field)

<a id="spotbugs-va-format-string-uses-newline"></a>

### `spotbugs/VA_FORMAT_STRING_USES_NEWLINE`

A SpotBugs bad practice pattern, `VA_FORMAT_STRING_USES_NEWLINE`.

- **Labels:** style
- **Why it is on:** SpotBugs reports code that breaks a recommended Java practice, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** See the tool's documentation: [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fs-format-string-should-use-n-rather-than-n-va-format-string-uses-newline).
- **Exception:** If this is intended, add `{"rule":"spotbugs/VA_FORMAT_STRING_USES_NEWLINE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#fs-format-string-should-use-n-rather-than-n-va-format-string-uses-newline)

<a id="spotbugs-va-primitive-array-passed-to-object-vararg"></a>

### `spotbugs/VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG`

A SpotBugs correctness pattern, `VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Pass a boxed array (Integer[]) or the elements individually; a primitive array arrives as one Object argument.
- **Exception:** If this is intended, add `{"rule":"spotbugs/VA_PRIMITIVE_ARRAY_PASSED_TO_OBJECT_VARARG","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#va-primitive-array-passed-to-function-expecting-a-variable-number-of-object-arguments-va-primitive-array-passed-to-object-vararg)

<a id="spotbugs-vo-volatile-increment"></a>

### `spotbugs/VO_VOLATILE_INCREMENT`

A SpotBugs multithreaded correctness pattern, `VO_VOLATILE_INCREMENT`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use AtomicInteger or AtomicLong (incrementAndGet) instead of ++ on a volatile field.
- **Exception:** If this is intended, add `{"rule":"spotbugs/VO_VOLATILE_INCREMENT","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#vo-an-increment-to-a-volatile-field-isn-t-atomic-vo-volatile-increment)

<a id="spotbugs-vo-volatile-reference-to-array"></a>

### `spotbugs/VO_VOLATILE_REFERENCE_TO_ARRAY`

A SpotBugs multithreaded correctness pattern, `VO_VOLATILE_REFERENCE_TO_ARRAY`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Use AtomicReferenceArray or replace the whole array with a copy; volatile covers the reference, not the elements.
- **Exception:** If this is intended, add `{"rule":"spotbugs/VO_VOLATILE_REFERENCE_TO_ARRAY","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#vo-a-volatile-reference-to-an-array-doesn-t-treat-the-array-elements-as-volatile-vo-volatile-reference-to-array)

<a id="spotbugs-vr-unresolvable-reference"></a>

### `spotbugs/VR_UNRESOLVABLE_REFERENCE`

A SpotBugs correctness pattern, `VR_UNRESOLVABLE_REFERENCE`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Add the missing class to the analysis classpath (the dependency in build.gradle), or remove the reference to it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/VR_UNRESOLVABLE_REFERENCE","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#vr-class-makes-reference-to-unresolvable-class-or-method-vr-unresolvable-reference)

<a id="spotbugs-vsc-vulnerable-security-check-methods"></a>

### `spotbugs/VSC_VULNERABLE_SECURITY_CHECK_METHODS`

A SpotBugs malicious code vulnerability pattern, `VSC_VULNERABLE_SECURITY_CHECK_METHODS`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted code could abuse, such as an exposed mutable field, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Make the security-checked method private or final, so a subclass cannot override it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/VSC_VULNERABLE_SECURITY_CHECK_METHODS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#vsc-non-private-and-non-final-security-check-methods-are-vulnerable-vsc-vulnerable-security-check-methods)

<a id="spotbugs-wa-await-not-in-loop"></a>

### `spotbugs/WA_AWAIT_NOT_IN_LOOP`

A SpotBugs multithreaded correctness pattern, `WA_AWAIT_NOT_IN_LOOP`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call Condition.await inside a while loop that rechecks the condition after waking.
- **Exception:** If this is intended, add `{"rule":"spotbugs/WA_AWAIT_NOT_IN_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#wa-condition-await-not-in-loop-wa-await-not-in-loop)

<a id="spotbugs-wa-not-in-loop"></a>

### `spotbugs/WA_NOT_IN_LOOP`

A SpotBugs multithreaded correctness pattern, `WA_NOT_IN_LOOP`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Call wait inside a while loop that rechecks the condition after waking.
- **Exception:** If this is intended, add `{"rule":"spotbugs/WA_NOT_IN_LOOP","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#wa-wait-not-in-loop-wa-not-in-loop)

<a id="spotbugs-wl-using-getclass-rather-than-class-literal"></a>

### `spotbugs/WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL`

A SpotBugs multithreaded correctness pattern, `WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Synchronize on the class literal Foo.class, or better a private static final lock Object, not getClass().
- **Exception:** If this is intended, add `{"rule":"spotbugs/WL_USING_GETCLASS_RATHER_THAN_CLASS_LITERAL","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#wl-synchronization-on-getclass-rather-than-class-literal-wl-using-getclass-rather-than-class-literal)

<a id="spotbugs-wmi-wrong-map-iterator"></a>

### `spotbugs/WMI_WRONG_MAP_ITERATOR`

A SpotBugs performance pattern, `WMI_WRONG_MAP_ITERATOR`.

- **Labels:** performance
- **Why it is on:** SpotBugs reports code that is correct but needlessly slow or wasteful, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Iterate map.entrySet() and read getKey() and getValue() instead of iterating keySet() and calling get(key).
- **Exception:** If this is intended, add `{"rule":"spotbugs/WMI_WRONG_MAP_ITERATOR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#wmi-inefficient-use-of-keyset-iterator-instead-of-entryset-iterator-wmi-wrong-map-iterator)

<a id="spotbugs-ws-writeobject-sync"></a>

### `spotbugs/WS_WRITEOBJECT_SYNC`

A SpotBugs multithreaded correctness pattern, `WS_WRITEOBJECT_SYNC`.

- **Labels:** bug
- **Why it is on:** SpotBugs reports code that is probably a concurrency bug, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Remove synchronized from writeObject, or synchronize the other methods that touch the same state.
- **Exception:** If this is intended, add `{"rule":"spotbugs/WS_WRITEOBJECT_SYNC","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#ws-class-s-writeobject-method-is-synchronized-but-nothing-else-is-ws-writeobject-sync)

<a id="spotbugs-xfb-xml-factory-bypass"></a>

### `spotbugs/XFB_XML_FACTORY_BYPASS`

A SpotBugs dodgy code pattern, `XFB_XML_FACTORY_BYPASS`.

- **Labels:** maintainability
- **Why it is on:** SpotBugs reports code that is confusing or likely to lead to errors, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Create XML objects through the factory (DocumentBuilderFactory, SAXParserFactory, TransformerFactory), not by instantiating an implementation class.
- **Exception:** If this is intended, add `{"rule":"spotbugs/XFB_XML_FACTORY_BYPASS","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#xfb-method-directly-allocates-a-specific-implementation-of-xml-interfaces-xfb-xml-factory-bypass)

<a id="spotbugs-xss-request-parameter-to-jsp-writer"></a>

### `spotbugs/XSS_REQUEST_PARAMETER_TO_JSP_WRITER`

A SpotBugs security pattern, `XSS_REQUEST_PARAMETER_TO_JSP_WRITER`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Escape the request value for HTML output, or use a templating layer that escapes by default, before writing it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/XSS_REQUEST_PARAMETER_TO_JSP_WRITER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#xss-jsp-reflected-cross-site-scripting-vulnerability-xss-request-parameter-to-jsp-writer)

<a id="spotbugs-xss-request-parameter-to-send-error"></a>

### `spotbugs/XSS_REQUEST_PARAMETER_TO_SEND_ERROR`

A SpotBugs security pattern, `XSS_REQUEST_PARAMETER_TO_SEND_ERROR`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Do not put the request value in the error message; send a fixed message, or escape the value for HTML first.
- **Exception:** If this is intended, add `{"rule":"spotbugs/XSS_REQUEST_PARAMETER_TO_SEND_ERROR","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#xss-servlet-reflected-cross-site-scripting-vulnerability-in-error-page-xss-request-parameter-to-send-error)

<a id="spotbugs-xss-request-parameter-to-servlet-writer"></a>

### `spotbugs/XSS_REQUEST_PARAMETER_TO_SERVLET_WRITER`

A SpotBugs security pattern, `XSS_REQUEST_PARAMETER_TO_SERVLET_WRITER`.

- **Labels:** security
- **Why it is on:** SpotBugs reports code that untrusted input can exploit, in the compiled classes of the main sources at medium confidence and above, plus the low-confidence rows of a chosen list of patterns; every pattern it reports fails the gate when the change adds it.
- **Allowed form:** Escape the request value for HTML output, or use a templating layer that escapes by default, before writing it.
- **Exception:** If this is intended, add `{"rule":"spotbugs/XSS_REQUEST_PARAMETER_TO_SERVLET_WRITER","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json. The message gives no exception route because the flagged code is a defect or has one exact fix; an entry still lifts it if a reviewer agrees.
- **See also:** [SpotBugs bug description](https://spotbugs.readthedocs.io/en/stable/bugDescriptions.html#xss-servlet-reflected-cross-site-scripting-vulnerability-xss-request-parameter-to-servlet-writer)
