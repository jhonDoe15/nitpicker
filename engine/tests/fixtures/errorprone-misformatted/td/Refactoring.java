package td;

import com.google.errorprone.BugCheckerRefactoringTestHelper;

class Refactoring {
  void test(BugCheckerRefactoringTestHelper helper) {
    helper
        .addInputLines("in/Test.java", "class Test { void f() {} }")
        .addOutputLines(
            "out/Test.java",
            """
            class Test { void g() {} }
            """)
        .doTest();
  }
}
