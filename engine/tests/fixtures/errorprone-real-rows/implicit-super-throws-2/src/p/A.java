package p;
import java.io.*;
import java.util.*;
public class A {
  static class P { P(String... s) throws IOException {} }
  static class Q extends P { Q() throws IOException { } }
  static class P2 { P2() throws IOException {} P2(int... i) {} }
  static class Q2 extends P2 { Q2() throws IOException { } }
  static class Q3 extends P2 { Q3() throws Exception { } }
  class Inner { Inner() throws IOException {} }
  class Inner2 extends Inner { Inner2() throws IOException {} }
  static class Gen<T> { Gen() throws IOException {} }
  static class Q4 extends Gen<String> { Q4() throws IOException {} }
  static class Q5 extends Gen { Q5() throws IOException {} }
  static class Q6 extends FileReader { Q6() throws IOException { super(new File("a")); } }
  static class Q7 extends Thread { Q7() throws InterruptedException {} }
  static class Q8 extends ObjectOutputStream { Q8() throws IOException {} }
  static class Q9 extends ObjectInputStream { Q9() throws IOException {} }
  static class Q10 extends ObjectInputStream { Q10() throws IOException, ClassNotFoundException {} }
  static class Q11 extends Exception { Q11() throws Exception {} }
  void m() throws IOException { new P() {}; new P2() { }; }
  static class Q12 extends P2 { Q12() throws IOException { this(1); } Q12(int i) throws IOException {} }
  static class Q13 extends P2 { Q13() throws IOException { super(1); } }
}
