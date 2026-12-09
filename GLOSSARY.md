# nitpicker

The words nitpicker's code and docs use for how a change is checked and what is reported.

## Language

### Comparing a change

**Differential gate**:
What nitpicker is: it analyzes a **Base** and a **Head**, matches **Findings** between them, and fails only on new **Enforceable findings** and **Tool errors**.

**Base**:
The snapshot the change is compared against: the merge base of the branch and its target.

**Head**:
The snapshot with the change applied.

**Fingerprint**:
The identity of a **Finding**, used to match it between **Base** and **Head**: tool, rule, path, symbol, analyzer-provided identity, classification and metric name. It has no line number.
_Avoid_: identity key

### What is reported

**Finding**:
One thing an **Analyzer** reports about a snapshot. Every finding is an **Enforceable finding**, a **Descriptive finding** or a **Tool error**.
_Avoid_: violation, issue, warning

**Enforceable finding**:
A **Finding** that fails the gate when the change adds it.

**Descriptive finding**:
A **Finding** that is reported as a change in a number, such as a metric, and never fails the gate.

**Tool error**:
A **Finding** that says a tool failed to run. It fails the gate.

### What runs

**Preset**:
The rules and tools nitpicker applies for one language: TypeScript, JavaScript, Python, Java, Kotlin or Go.

**Analyzer**:
A named step that examines one snapshot and reports **Findings**, such as `coding-standards`.

**Ingester**:
Code that turns a tool's report into **Findings**.

### Allowing a finding

**Exception**:
An entry in `nitpicker.config.json` that allows a **Finding**, with the rule, the paths and a reason. An inline suppression comment is not an exception.
_Avoid_: suppression, ignore

**Legacy inventory**:
The file (`nitpicker.legacy.json` by default) that lists the `coding-standards` sites that existed when a project adopted nitpicker. Only the listed sites are allowed, up to their count.
_Avoid_: baseline

### Working on nitpicker itself

**Self-gate**:
nitpicker checking a change to its own repository against the remote's default branch.
