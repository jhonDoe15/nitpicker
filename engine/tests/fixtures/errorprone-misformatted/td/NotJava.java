package td;

import com.google.errorprone.CompilationTestHelper;

class NotJava {
  void test(CompilationTestHelper helper) {
    helper.addSourceLines("Test.java", "this is not java at all {{{");
  }
}
