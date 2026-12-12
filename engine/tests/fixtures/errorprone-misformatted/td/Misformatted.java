package td;

import com.google.errorprone.CompilationTestHelper;

class Misformatted {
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
