package s;
import java.io.*; import java.sql.*;
class De { boolean stop; InputStream in; De z; OutputStream out;
  static class K extends Exception { } static class NN extends K { } static class NE extends K { }
  String create(String p, byte[] d, int m) throws K { return p; }
  String a01(String path, byte[] data, int mode) throws K {
    for (; ; ) {
      try {
        return z.create(path, data, mode);
      } catch (NN e) {
        try {
          z.create(path, new byte[0], 4);
        } catch (NE ne) {
          // someone
        }
      }
    }
  }
  void a02() {
    while (!stop) {
      try {
        in.read();
      } catch (OutOfMemoryError e) {
        System.gc();
        try { Thread.sleep(60000); } catch (Exception ie) {}
      } catch (Exception e) {
        System.gc();
      }
    }
    System.gc();
  }
  void a03() throws IOException {
    try {
      in.read();
      System.gc();
    } catch (Exception e) {
      try {
        if (out != null) {
          out.close();
        }
        this.a02();
      } catch (Exception ex) {}
      throw new IOException(e);
    }
  }
  String a04(java.util.Enumeration<java.net.URL> r) {
    while (r.hasMoreElements()) {
      try (InputStream i = r.nextElement().openStream()) {
        java.util.jar.Manifest m = new java.util.jar.Manifest(i);
        String s = m.getMainAttributes().getValue("Start-Class");
        if (s != null) {
          return s;
        }
      }
      catch (Exception ex) {
        // Ignore
      }
    }
    return null;
  }
  PreparedStatement a05(Connection c, String sql) throws SQLException {
    try
    {
      PreparedStatement s = c.prepareStatement(sql);
      return s;
    }
    catch (SQLException | RuntimeException e)
    {
      try { c.close(); } catch (SQLException ignored) {}
      throw e;
    }
  }
  void a06(InputStream fin) {
    try {
      System.gc();
      return;
    }
    catch (IllegalStateException e) {
      throw new RuntimeException(e.toString(), e);
    }
    finally {
      if (fin != null)
        try {
          fin.close();
        }
        catch (IOException e) {}
    }
  }
}
