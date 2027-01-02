package s;
import java.io.*;
import java.sql.*;
class Dg { boolean stop; InputStream in; Dg z; OutputStream out; Connection c;
  void c01() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
  }
  void c02() throws Exception {
try {
c.commit();
} catch (SQLException e) {
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
  }
  void c03() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { c.close(); } catch (SQLException q) {}
throw e;
}
  }
  void c04() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { c.close(); } catch (SQLException ignored) {}
throw new IOException(e);
}
  }
  void c05() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { c.commit(); } catch (SQLException ignored) {}
throw e;
}
  }
  void c06() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { c.close(); } catch (SQLException ignored) {}
System.gc();
}
  }
  void c07() throws Exception {
try {
c.commit();
} catch (IllegalStateException e) {
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
  }
  void c08() throws Exception {
try {
c.commit();
} catch (Exception e) {
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
  }
  void c09() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { in.close(); } catch (IOException q) {}
throw e;
}
  }
  void c10() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { in.read(); } catch (IOException q) {}
throw e;
}
  }
  void c11() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { in.read(); } catch (Exception q) {}
throw e;
}
  }
  void c12() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { in.close(); } catch (Exception q) {}
throw e;
}
  }
  void c13() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { in.close(); in.close(); } catch (Exception q) {}
throw e;
}
  }
  void c14() throws Exception {
try {
c.commit();
} catch (SQLException | RuntimeException e) {
try { in.close(); in.close(); } catch (Exception ignored) {}
throw e;
}
  }
  void c15() throws Exception {
try {
in.read();
} finally {
try { in.read(); } catch (IOException q) { }
}
  }
  void c16() throws Exception {
try {
in.read();
} finally {
try { in.close(); } catch (IOException q) { }
}
  }
  void c17() throws Exception {
try {
in.read();
} catch (IllegalStateException e) {
System.gc();
if (stop) {
try { in.close(); } catch (IOException q) { }
}
System.gc();
}
  }
  void c18() throws Exception {
try {
in.read();
} catch (IllegalStateException e) {
System.gc();
System.gc();
System.gc();
try { in.close(); } catch (IOException q) { }
System.gc();
}
  }
  void c19() throws Exception {
try {
in.read();
} catch (IllegalStateException e) {
System.gc();
System.gc();
System.gc();
try { in.read(); } catch (IOException q) { }
System.gc();
}
  }
  void c20() throws Exception {
try {
in.read();
} catch (IllegalStateException e) {
throw e;
}
try { in.read(); } catch (IOException q) { }
System.gc();
  }
  void c21() throws Exception {
try {
in.read();
try { in.read(); } catch (IOException q) { }
} catch (IllegalStateException e) {
throw e;
}
System.gc();
  }
}
