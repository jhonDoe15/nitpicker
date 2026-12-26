import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { effectNoManualErrorTagRule, rule as errorTag } from './effect-no-manual-error-tag.mts';
import {
  effectNoManualTagComparisonRule,
  rule as tagComparison,
} from './effect-no-manual-tag-comparison.mts';
import {
  effectNoManualTaggedConstructionRule,
  rule as taggedConstruction,
} from './effect-no-manual-tagged-construction.mts';

const ruleTester = typescriptRuleTester();
const EFFECT = { validation: ['effect'], logger: [] };
const NONE = { validation: ['zod'], logger: [] };

ruleTester.run(
  'effect-no-manual-error-tag',
  effectNoManualErrorTagRule(EFFECT),
  {
    valid: cases([
      'program.pipe(Effect.catchTag("NotFound", () => Effect.succeed(null)));',
      'program.pipe(Effect.catchAll((error) => Effect.fail(error)));',
      'program.pipe(Effect.map((value) => value._tag === "Some"));',
      'const isMissing = (error) => error._tag === "NotFound";',
      'Effect.catch(Effect.sync(() => state._tag === "Ready"), recover);',
      'run((error) => error._tag === "NotFound");',
      'Effect["catch"](program, (error) => error._tag === "NotFound");',
      'service.effects.catchAll(program, (error) => error._tag === "NotFound");',
      'program.pipe(Effect.catchAll((error) => error.kind === "NotFound"));',
      `program.pipe(Effect.catchAll((error) => error._tag === \`Not\${suffix}\`));`,
      'program.pipe(Effect.catchAll((error) => error._tag < "NotFound"));',
      'program.pipe(Effect.catchAll((error) => { switch (error.kind) { default: return error; } }));',
    ]),
    invalid: [
      {
        code: 'program.pipe(Effect.catchAll((error) => error._tag === "NotFound" ? Effect.succeed(null) : Effect.fail(error)));',
        errors: [{ messageId: 'manualErrorTag', data: { method: 'catchAll' } }],
      },
      {
        code: 'Effect.catch(program, (error) => { switch (error._tag) { case "A": return a; default: return b; } });',
        errors: [{ messageId: 'manualErrorTag', data: { method: 'catch' } }],
      },
      {
        code: 'program.pipe(Effect.catchIf((error) => error._tag === "Timeout", retry));',
        errors: [{ messageId: 'manualErrorTag', data: { method: 'catchIf' } }],
      },
    ],
  },
  { libraries: EFFECT },
);

ruleTester.run(
  'effect-no-manual-error-tag outside Effect projects',
  effectNoManualErrorTagRule(NONE),
  {
    valid: cases(['program.pipe(Effect.catchAll((error) => error._tag === "A" ? a : b));']),
    invalid: [],
  },
  { libraries: NONE },
);

ruleTester.run(
  'effect-no-manual-tag-comparison',
  effectNoManualTagComparisonRule(EFFECT),
  {
    valid: cases([
      'Match.value(result).pipe(Match.tag("Ok", onOk), Match.exhaustive);',
      'if (Predicate.isTagged(result, "Ok")) { use(result); }',
      'if (result.kind === "Ok") { use(result); }',
      'if (result._tag === other._tag) { use(result); }',
      'program.pipe(Effect.catchAll((error) => error._tag === "A" ? a : b));',
    ]),
    invalid: [
      {
        code: 'if (result._tag === "Ok") { use(result); }',
        errors: [{ messageId: 'manualTagComparison' }],
      },
      {
        code: 'const done = "Done" !== state._tag;',
        errors: [{ messageId: 'manualTagComparison' }],
      },
      {
        code: 'switch (event._tag) { case "Start": start(); break; }',
        errors: [{ messageId: 'manualTagComparison' }],
      },
    ],
  },
  { libraries: EFFECT },
);

ruleTester.run(
  'effect-no-manual-tagged-construction',
  effectNoManualTaggedConstructionRule(EFFECT),
  {
    valid: cases([
      'const error = new NotFound({ id });',
      'Match.value(event).pipe(Match.when({ _tag: "Start" }, start), Match.orElse(other));',
      'Match.when({ _tag: "Start", payload: { _tag: "Inner" } }, start);',
      'const event = { kind: "Start" };',
      'const event = { _tag: tag };',
    ]),
    invalid: [
      {
        code: 'const error = { _tag: "NotFound", id };',
        errors: [{ messageId: 'manualTaggedConstruction', data: { tag: 'NotFound' } }],
      },
      {
        code: 'return Effect.fail({ "_tag": "Timeout" });',
        errors: [{ messageId: 'manualTaggedConstruction', data: { tag: 'Timeout' } }],
      },
    ],
  },
  { libraries: EFFECT },
);

ruleTester.run(
  'effect-no-manual-tagged-construction outside Effect projects',
  effectNoManualTaggedConstructionRule(NONE),
  {
    valid: cases(['const action = { _tag: "Start" };']),
    invalid: [],
  },
  { libraries: NONE },
);

const LIBRARIES_OF_THE_RUN = 'with the libraries of the run';

ruleTester.run(`effect-no-manual-error-tag ${LIBRARIES_OF_THE_RUN}`, errorTag, {
  valid: ['program.pipe(Effect.catchAll((error) => error._tag === "NotFound"));'],
  invalid: [],
});

ruleTester.run(`effect-no-manual-tag-comparison ${LIBRARIES_OF_THE_RUN}`, tagComparison, {
  valid: ['const missing = value._tag === "None";'],
  invalid: [],
});

ruleTester.run(`effect-no-manual-tagged-construction ${LIBRARIES_OF_THE_RUN}`, taggedConstruction, {
  valid: ['const missing = { _tag: "None" };'],
  invalid: [],
});
