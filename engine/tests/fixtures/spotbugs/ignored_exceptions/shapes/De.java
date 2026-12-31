package shapes;
import java.io.*; import java.util.*;
class De { int f; Object o; 
  void work() throws Exception { } void io() throws IOException { } int num() throws Exception { return 1; }
  void a01() { try { work(); } catch (Exception e) { } }
  void a02() { try { work(); } catch (Exception e) {
    } }
  void a03() { try { work(); } catch (Exception e) {
      // ignored
    } }
  void a04() {
    try {
      work();
    } catch (Exception e) {
    }
  }
  void a05() {
    try {
      work();
    } catch (Exception e) {
      // ignored
    }
  }
  void a06() {
    try {
      work();
    } catch (Exception e) { }
  }
  void a07() {
    try {
      work();
    } catch (Exception e) { }
    f++;
  }
  void a08() {
    try {
      work();
    } catch (Exception e) {
    }
    f++;
  }
  int a09() {
    try {
      return num();
    } catch (Exception e) {
    }
    return 1;
  }
  int a10() {
    try {
      return num();
    } catch (Exception e) { }
    return 1;
  }
  int a11() {
    try {
      return num();
    } catch (Exception e) { return 1; }
  }
  void a12() {
    try {
      work();
    } catch (Exception e) { return; }
    f++;
  }
  void a13() {
    try {
      io();
    } catch (IOException e) {
    }
  }
  void a14() {
    try {
      io();
    } catch (RuntimeException | IOException e) {
    }
  }
  void a15() {
    try {
      work();
    } catch (Throwable e) {
    }
  }
  void a16() {
    try {
      f = 1 / f;
    } catch (RuntimeException e) {
    }
  }
  void a17() {
    try {
      f = 1 / f;
    } catch (Error e) {
    }
  }
  void a18() {
    try {
      Thread.sleep(1);
    } catch (InterruptedException e) {
    }
  }
  void a19() {
    try {
      ((Cloneable2) o).clone();
    } catch (CloneNotSupportedException e) {
    }
  }
  void a20() {
    try {
      f = Integer.parseInt("a");
    } catch (NumberFormatException e) {
    }
  }
  void a21() {
    try {
      Class.forName("a");
    } catch (ClassNotFoundException e) {
    }
  }
  void a22() {
    try {
      work();
    } catch (Exception ignored) {
    }
  }
  void a23() {
    try {
      work();
    } catch (Exception ignore) { }
  }
  void a24(InputStream i) {
    try {
      i.close();
    } catch (Exception e) {
    }
  }
  void a25(InputStream i) {
    try {
      i.close();
    } catch (IOException e) {
    }
  }
  void a26() {
    for (int i = 0; i < 3; i++) {
      try {
        work();
      } catch (Exception e) {
      }
    }
  }
  void a27() {
    for (int i = 0; i < 3; i++) {
      try {
        work();
      } catch (Exception e) {
        continue;
      }
      f++;
    }
  }
  void a28() {
    while (f > 0) {
      try {
        work();
      } catch (Exception e) {
        break;
      }
    }
  }
  void a29() {
    if (f > 0) {
      try {
        work();
      } catch (Exception e) {
      }
    } else {
      f++;
    }
  }
  void a30() {
    try {
      work();
    } catch (Exception e) {
    } finally {
      f++;
    }
  }
  void a31() {
    try {
      work();
    } catch (Exception e) {
      ;
    }
  }
  void a32() {
    try {
      work();
    } catch (Exception e) {
      Exception q = e;
    }
  }
  void a33() {
    try {
      work();
    } catch (IllegalStateException e) {
    } catch (Exception e) {
    }
  }
  void a34() {
    try {
      work();
    } catch (IllegalStateException e) {
      f++;
    } catch (Exception e) {
    }
  }
  void a35() {
    Runnable r = () -> {
      try {
        work();
      } catch (Exception e) {
      }
    };
  }
  void a36() {
    try { work(); } catch (Exception e) { } f++;
  }
  void a37() {
    try { work(); } catch (Exception e) { }
    try { work(); } catch (Exception e) { }
    f++;
  }
  static { try { new De().work(); } catch (Exception e) { } }
  { try { new De().work(); } catch (Exception e) { } }
  De() { try { work(); } catch (Exception e) { } }
  De(int k) {
    try {
      work();
    } catch (Exception e) {
    }
  }
  Object a38() {
    try {
      work();
    } catch (Exception e) {
      return null;
    }
    return o;
  }
  Object a39() {
    try {
      work();
    } catch (Exception e) {
    }
    return null;
  }
  void a40() {
    try {
      work();
    } catch (Exception e) {
      System.exit(1);
    }
  }
  void a41() {
    try {
      work();
    } catch (Exception e) { /* nothing */ }
  }
  void a42() {
    try {
      work();
    } catch (Exception e) { // nothing
    }
  }
  void a43() {
    try {
      work();
    } catch (Exception e) {

    }
  }
  void a44() {
    try {
      work();
    }
    catch (Exception e)
    {
    }
  }
  void a45() {
    try {
      work();
    }
    // before
    catch (Exception e) {
    }
  }
  void a46() {
    try {
      work();
    } catch (Exception e) {
    }
    // after
  }
  void a47() {
    synchronized (this) {
      try {
        work();
      } catch (Exception e) {
      }
    }
  }
  void a48() {
    try (InputStream i = new FileInputStream("a")) {
      work();
    } catch (Exception e) {
    }
  }
  boolean a49() {
    boolean r = false;
    try {
      work();
      r = true;
    } catch (Exception e) {
    }
    return r;
  }
  void a50() {
    try {
      new FileInputStream("a").close();
    } catch (Exception e) {
    }
  }
}
class Cloneable2 implements Cloneable { public Object clone() throws CloneNotSupportedException { return super.clone(); } }
