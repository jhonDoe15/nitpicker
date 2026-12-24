import type { RuleNote } from '../../typed/entry-types.mts';

export const DESIGN_NOTES: Readonly<Record<string, RuleNote>> = {
  'mutable-state-escape': [
    'A caller in another module that changes (push, add, put, an element assignment) a private mutable field of a class through the value an exported member of that class returned.',
    'An owner that hands out its own mutable state no longer controls it, so its rules can be broken from anywhere.',
    'Return a copy or a read-only view, or add an operation to the owner that makes the change.',
  ],
  'context-threading': [
    'A parameter of a project type with 5 or more fields passed whole through 2 or more callables, one in another module, that together read one field of it.',
    'Passing a whole context for one of its fields makes every caller build all of it and hides what the code really needs.',
    'Pass only that field, or a narrower type that has it.',
  ],
  'caller-protocol': [
    'The same 3 or more calls in a row on one value of a project class, repeated by 3 or more callables in 2 or more modules.',
    'A sequence every caller has to repeat is knowledge the class should own; each copy can get the order or the cleanup wrong.',
    'Give the class one operation that runs the steps, and call that.',
  ],
  'protocol-contract': [
    'A call that breaks a lifecycle the project lists in `protocols`: an `open` member without a `close` member on every exit, or a listed step before `open`.',
    'A resource used out of order or left open leaks or fails at run time.',
    'Call the steps in the listed order and close on every exit, for example in a `finally` block.',
  ],
  'forwarding-chain': [
    'Two or more forwarding hops in a row, each into another module, that pass the same parameters in order and return the result unchanged, with the same parameter and return types.',
    'Layers that only forward add indirection without hiding anything, so every reader has to follow them to find the code that works.',
    'Call the last function directly, or give the middle layers work of their own.',
  ],
  'disjoint-consumer-groups': [
    'The exported members of one class, used from other modules, that split into 2 or more groups that no caller module uses together, that share no field or helper, that each use a field and that each have 2 or more members calling other project code.',
    'A class that serves unrelated groups of callers with separate state is several classes in one, so a change for one group touches the others.',
    'Split the class along the groups.',
  ],
  'data-clump': [
    'The same 3 or more typed parameters (names and types) in 3 or more exported functions of 2 or more modules.',
    'Values that always travel together are a concept with no type, so their rules are checked in many places or nowhere.',
    'Give them one value type that owns their rules, and pass that instead.',
  ],
  'repeated-policy-decision': [
    'Two decisions in different modules over the same enum or field that group its constants the same way, with an arm covering 2 or more constants. At least two of the places have to ask a yes or no question: an equality test, `matches!`, or a `switch` or `match` whose arms are just `true` and `false`. A `switch` that names every case to pick a value for each groups constants as a side effect.',
    'A grouping repeated in several places is a rule of its own; a new constant has to be added to every copy.',
    'Give the type one function that answers the question, and call it from each place.',
  ],
  'shallow-module': [
    'A package (in Rust, a module with its `pub` items) whose exported interface (4 or more members, a cost of 12 or more counting one per member and one per parameter, overloads once) has under 2 statements of implementation behind each unit of cost, with 4 or more method, function and constructor bodies of which half are one statement or less and 3 in 10 pass their parameters on unchanged. Overrides, accessors, value factories, constants, data types, framework entry points (request mappings, listeners, `@Bean` methods) and abstract members that the package does not implement are left out; an override counts where it implements an interface of another package that nobody implements there. In Rust an `impl Trait for` block is an override, functions that are `main`, `extern` or exported by an attribute (`#[no_mangle]`, `wasm_bindgen`, routes and the like) are entry points, a method that forwards to a wrapped standard collection is an accessor, and test code is left out. In TypeScript and JavaScript a package is a workspace package whose entry files export something (its interface is what they export, through its own re-exports), and otherwise a folder (its interface is what its files export); decorated methods are entry points, `override` members never count, and CommonJS exports are not read.',
    'A module is worth its interface when it hides more than it asks callers to learn. A layer that repeats the interface below it makes every reader learn two interfaces for one piece of work.',
    'Merge the layer into the one it forwards to, or move the work its callers do around these calls behind it.',
  ],
};
