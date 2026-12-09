package com.google.errorprone;

public class BugCheckerRefactoringTestHelper {
  public static BugCheckerRefactoringTestHelper newInstance() {
    return new BugCheckerRefactoringTestHelper();
  }

  public ExpectOutput addInputLines(String path, String... lines) {
    return new ExpectOutput();
  }

  public final class ExpectOutput {
    public BugCheckerRefactoringTestHelper addOutputLines(String path, String... lines) {
      return BugCheckerRefactoringTestHelper.this;
    }
  }

  public void doTest() {}
}
