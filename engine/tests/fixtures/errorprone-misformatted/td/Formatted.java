package td;

import com.google.errorprone.CompilationTestHelper;

class Formatted {
  void test(CompilationTestHelper helper) {
    helper.addSourceLines(
        "Test.java",
        """
        class Test {
          void f() {}
        }
        """);
  }
}
