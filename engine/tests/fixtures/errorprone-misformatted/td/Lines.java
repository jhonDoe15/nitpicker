package td;

import com.google.errorprone.BugCheckerRefactoringTestHelper;
import com.google.errorprone.CompilationTestHelper;

class Lines {
  void test(CompilationTestHelper helper, BugCheckerRefactoringTestHelper refactoring) {
    helper.addSourceLines("Test.java", "class Test {", "void f() {}", "}");
    helper.addSourceLines("Test.java", "class Test {" + "void f() {} }");
    helper.addSourceLines("Test.java", ("class Test {void f() {} }"));
    helper.addSourceFile("class Test {void f() {} }");
    refactoring.addInputLines("in/Test.java", "class Test {", "}").addOutputLines("out/Test.java", "class Test {", "}");
  }
}
