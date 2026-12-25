# Infer: why it is not integrated

Infer v1.3.0 (RacerD, Starvation and Scope Leakage) was run on 17 small Java classes and on Apache
Commons Lang through `javac`, Gradle and Maven. It is not integrated, for four reasons that each hold
on their own:

1. **License.** The Java analyzer inside the release is built on Sawja, which is GPL-3.0-or-later, and
   the archive carries no notice for it. Infer without its Java analyzers has nothing to offer a Java or
   Kotlin project. [mindset.md](mindset.md) requires permissive dependencies.
2. **Little added value.** It adds lock-order inversion, and races between methods of a class that is
   annotated `@ThreadSafe` or already uses `synchronized`. Starvation needs a UI-thread annotation and
   Scope Leakage a configuration of the project's scopes. A racy class with no annotation and no lock is
   not reported. On Commons Lang (249 files) it reported three races, all in one class.
3. **Cost.** It needs a second build, because it captures the compiler calls of a clean build (an
   up-to-date build is analyzed as empty and passes), about twice the CPU time of the compile, and
   1.2 GB on disk.
4. **Identity.** The `key` of a report is file name, method name and bug type, so two classes of the same
   name in different packages share it.

Kotlin support captures `kotlinc` calls only, not a Gradle or Maven build, so it was not run.

The ideas worth having became rules of their own: remote I/O while holding a lock or transaction (#317),
blocking calls in async code (#315), locks taken in opposite orders (#553), a field locked in one method
and written without the lock in another (#554), and the Spring rules `spring-scope-capture` and
`spring-request-state`.

If the license changes, the way in is `report.json`, with an identity built from the file path, the
qualified procedure and the issue type.
