package td;

import com.google.errorprone.CompilationTestHelper;

class Quiet {
  @SuppressWarnings("MisformattedTestData")
  void test(CompilationTestHelper helper) {
    helper.addSourceLines("Test.java", "class Test {void f() {} }");
  }
}
