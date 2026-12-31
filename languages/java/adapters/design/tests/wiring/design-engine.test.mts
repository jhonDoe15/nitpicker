import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { temporaryRootMaker } from "../../../../../../core/test-support/temporary-roots.mts";
import { withEngineNoticesSync } from "../../../../../../shared/engine/notices/notice-scope.mts";
import { fieldOf } from "../../../../../../shared/values/readers.mts";
import { gradleDesignFindings, mavenDesignFindings } from "../../design-modules.mts";
import { DESIGN_FACTS_FAILURE_RULE, designFindings } from "../../design-findings.mts";
import { produceDesignFacts } from "../../producer/design-facts.mts";

const SINGLE = [{ dir: "", sourceRoots: ["src/main/java"], published: false }];
const makeRoot = temporaryRootMaker("nitpicker-design-engine-test-");

function project(): string {
  const root = makeRoot();
  mkdirSync(path.join(root, "src/main/java"), { recursive: true });
  writeFileSync(path.join(root, "src/main/java/A.java"), "class A {}\n");
  return root;
}

describe("the design facts from the engine", () => {
  it("gives an empty bundle and a run note with the engine off, without starting it", () => {
    const { value, runNotes } = withEngineNoticesSync(() =>
      produceDesignFacts({
        projectRoot: project(),
        modules: SINGLE,
        environment: { NITPICKER_ENGINE: "off" },
      }),
    );

    expect(fieldOf(value, "callables")).toEqual([]);
    expect(runNotes.map((note) => note.message).join()).toContain("The design rules did not run");
  });

  it("fails with what the engine wrote when it cannot give the facts", () => {
    const root = project();
    const binary = path.join(root, "nitpicker-engine");
    writeFileSync(binary, "");

    expect(() =>
      produceDesignFacts({
        projectRoot: root,
        modules: SINGLE,
        environment: { NITPICKER_ENGINE: binary },
        engine: { run: () => ({ status: 3, stdout: "", stderr: "A.java: syntax error\n" }) },
      }),
    ).toThrow(new Error("A.java: syntax error"));
  });

  it("checks the files the engine read and names the ones it left out", () => {
    const root = project();
    const broken = Array.from({ length: 6 }, (_, at) => `B${String(at)}.java`);
    for (const name of broken) {
      writeFileSync(path.join(root, "src/main/java", name), "class {\n");
    }

    const found = designFindings({ projectRoot: root, listModules: () => SINGLE, policy: {} });

    expect(found.map((finding) => [finding.rule, finding.classification])).toEqual([
      [DESIGN_FACTS_FAILURE_RULE, "tool-error"],
    ]);
    expect(found[0]?.message).toContain("src/main/java/B0.java (syntax error at line 1)");
    expect(found[0]?.message).toContain("and 1 more");
  });

  it("does not judge a contract when a file was left out", () => {
    const root = project();
    const sources = {
      "Pool.java": "class Pool { void acquire() {} void release() {} }\n",
      "User.java": "class User { void use(Pool pool) { pool.acquire(); } }\n",
    };
    for (const [name, source] of Object.entries(sources)) {
      writeFileSync(path.join(root, "src/main/java", name), source);
    }
    const policy = { protocols: [{ type: "Pool", open: ["acquire"], close: ["release"] }] };
    const rules = () =>
      designFindings({ projectRoot: root, listModules: () => SINGLE, policy }).map(
        (finding) => finding.rule,
      );

    expect(rules()).toEqual(["protocol-contract"]);
    writeFileSync(path.join(root, "src/main/java/Broken.java"), "class {\n");
    expect(rules()).toEqual([DESIGN_FACTS_FAILURE_RULE]);
    expect(
      designFindings({ projectRoot: root, listModules: () => SINGLE, policy })[0]?.message,
    ).toContain("protocol-contract was skipped, as it needs every file");
  });

  it.each([
    ["was killed", undefined],
    ["ended well and wrote no file", 0],
  ])("reports a tool error, never a clean result, when the engine %s", (_case, status) => {
    const root = project();
    const binary = path.join(root, "nitpicker-engine");
    writeFileSync(binary, "");

    const found = designFindings({
      projectRoot: root,
      listModules: () => SINGLE,
      policy: {},
      environment: { NITPICKER_ENGINE: binary },
      engine: { run: () => ({ status, stdout: "", stderr: "" }) },
    });

    expect(found.map((finding) => finding.classification)).toEqual(["tool-error"]);
  });

  it("fails with the exit status when the engine wrote nothing", () => {
    const root = project();
    const binary = path.join(root, "nitpicker-engine");
    writeFileSync(binary, "");

    expect(() =>
      produceDesignFacts({
        projectRoot: root,
        modules: SINGLE,
        environment: { NITPICKER_ENGINE: binary },
        engine: { run: () => ({ status: 101, stdout: "", stderr: "" }) },
      }),
    ).toThrow(new Error("exit status 101"));
  });
});

describe("the design findings of a build", () => {
  const environment = { NITPICKER_ENGINE: "off" };
  const options = { environment, policy: undefined };

  it("takes the preset from the policy of a Gradle run, java without one", () => {
    const root = project();

    for (const policy of [undefined, {}]) {
      const { value } = withEngineNoticesSync(() =>
        gradleDesignFindings({
          projectRoot: root,
          modules: SINGLE,
          options: { ...options, policy },
          reportBase: path.join(root, "build"),
        }),
      );

      expect(value).toEqual([]);
    }
  });

  it("takes the preset from the policy of a Maven run, java without one", () => {
    const root = project();
    mkdirSync(path.join(root, "target/nitpicker"), { recursive: true });
    writeFileSync(path.join(root, "target/nitpicker/manifest.json"), "{}");

    for (const policy of [undefined, {}]) {
      const { value } = withEngineNoticesSync(() =>
        mavenDesignFindings(root, [root], { ...options, policy }),
      );

      expect(value).toEqual([]);
    }
  });
});
