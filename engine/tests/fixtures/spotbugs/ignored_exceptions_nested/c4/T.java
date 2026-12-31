package c4;
import java.io.*;
import java.sql.*;
class T {
  void one(InputStream i) {
    try {
      i.close();
      i.close();
    } catch (FileNotFoundException e) {
    } catch (IOException e) {
      i.hashCode();
    }
  }
  void two(InputStream i, Connection c) {
    try {
      i.close();
      c.close();
    } catch (IOException e) {
    } catch (SQLException e) {
    }
  }
  void two2(InputStream i, Connection c) {
    try {
      i.close();
      c.close();
    } catch (IOException e) {
    } catch (SQLException e) {
    }
    i.hashCode();
  }
  void two3(InputStream i, Connection c) {
    try {
      i.close();
      c.close();
    } catch (IOException e) {
      // nothing
    } catch (SQLException e) {
      c.hashCode();
    }
    i.hashCode();
  }
  void one2(InputStream i) {
    try {
      i.close(); Class.forName("x");
    } catch (Exception e) {
    }
  }
  void one3(Object i) throws Exception {
    try {
      i.hashCode(); Class.forName("x");
    } catch (ClassNotFoundException e) {
    }
  }
  void one4(Object i) throws Exception {
    try {
      Class.forName("x");
      i.wait(); 
    } catch (ClassNotFoundException e) {
    }
  }
  void two7(InputStream i, Connection c) {
    try { i.close(); c.close(); }
    catch (IOException e) { }
    catch (SQLException e) { }
    i.hashCode();
  }
  void two8(InputStream i, Connection c) {
    try { i.close(); c.close(); }
    catch (InterruptedIOException e) { }
    catch (Exception e) { }
  }
}
