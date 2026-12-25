# Tools evaluated and not integrated

Part of the [Java preset guide](../java-preset.md).

- [Infer](../infer-evaluation.md) (RacerD, Starvation, Scope Leakage): not integrated. The Java analyzer of the
  release includes GPL-3.0-or-later code, it adds only a few annotation-driven checks over the shipped
  tools, and its finding key collides across packages.
- [BlockHound](../blockhound-evaluation.md) (runtime blocking-call detection in reactive tests): not
  integrated by nitpicker, left to the project as its own opt-in, expected to work in Gradle and Maven
  builds because PIT gets the test JVM's arguments (see [Slice 7](slice-7-mutation-with-pit.md)). The page
  says what a project has to add to its build.
