// @vitest-environment jsdom
import { sum } from "./pure";

it("adds", () => {
  expect(sum(1, 2)).toBe(3);
});
