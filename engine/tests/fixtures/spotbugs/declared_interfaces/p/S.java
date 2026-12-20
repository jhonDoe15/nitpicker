package p;
import java.util.*;
class S1 extends HashMap<String, String> implements Cloneable {}
class S2 extends HashMap<String, String> implements Cloneable, Map<String, String> {}
class S3 extends ArrayList<String> implements Iterable<String> {}
class S4 extends ArrayList<String> implements java.io.Serializable {}
class S5 extends Thread implements Runnable {
  int f;

  S5() {
    f = 1;
  }
  void m() {}
}
class S6 extends Thread implements Runnable {
  int f = 2;
  void m() {
    f = 3;
  }
}
