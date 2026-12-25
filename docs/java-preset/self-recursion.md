# Self-recursion

A method or function that calls itself, directly or through another function of the same file, is an enforceable
`pmd/SelfRecursion` finding (`languages/java/adapters/review-rules/self-recursion/`), in the Java and Kotlin
presets alike. Recursion over input of unknown depth overflows the stack. The rule is read from the main sources
of every module and printed as a PMD rule, so it runs the same on Gradle and Maven builds. The finding is on the
recursive call.

- **Direct recursion:** a call `name(...)` or `this.name(...)` inside the body of a method or function called
  `name` with the same number of arguments. For Java overloads of equal arity, a unique exact match on
  parameter types or simple string, decimal integer and boolean literals identifies the target.
  Java calls resolve within the declaring class. A static qualifier must match that class, including
  any enclosing types named in the call. For example, `Walker.Proto.parseFrom(n)` can recurse inside
  `Walker.Proto`, while the same call in `Walker` delegates to the nested class.
- **Mutual recursion:** two or more functions of one file that call each other (`isEven` and `isOdd`). The cycle is
  reported once, on the call of the function declared first.
- **Allowed forms, not reported:** a retry or poll written as a loop over attempt numbers; a tree walk (directories,
  AST, JSON) written as a loop over a worklist (`Deque`, `ArrayDeque`) that each step adds the node's children to; flat
  data handled with a stream (`map`, `flatMap`) or, in Kotlin, `map`, `flatMap` or `fold`.
- **Fixed depth, not reported:** a recursion in which every call of the cycle passes on one whole-number parameter
  that counts the calls (`depth + 1`), when no way around the cycle misses a comparison of it with a number, or a
  constant of the same file, of at most 500 (`if (depth > MAX_DEPTH) return null;`). The comparison may be an `if`, an
  arm of `? :` or an operand of `&&` and `||`; a branch of a Kotlin `when` is not read as one. A parameter that is
  written, a limit handed in by the caller and a constant of another file prove nothing, so those are reported,
  and so is a Kotlin cycle that calls a function without its counter, which starts again at the default (`f(node.right)`).
- **Not reported:** an overload that delegates to another overload with a different number of arguments, an ambiguous
  overload, a call on another receiver (`child.walk()`), a call on a call result, an array element or a cast (
  `inner().find(id)`, `kids[i].walk()`, `((Node) o).walk()`), a call on a variable that is not declared with the class's type inside that class, a call inside a
  callback handed to `schedule`, `scheduleAtFixedRate`, `addListener`, `subscribe` and the like, test sources, and a
  method whose body has no condition, loop, `try` or `throw`, which Error Prone `InfiniteRecursion` already reports.

The message names the function and the allowed forms, and ends with the exception sentence for
`{ "rule": "pmd/SelfRecursion", "paths": ["<file>"], "reason": "..." }`; an exception fits only when the recursion
is bounded and deliberate. Tests: `adapters/review-rules/self-recursion/`. The Go counterpart is
`go-rules/self-recursion`; the TypeScript, JavaScript and Python counterparts are listed in their presets.
