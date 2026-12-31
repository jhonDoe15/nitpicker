package c7;
import java.io.*;
import java.sql.*;
class T {
  void a(InputStream i, Connection c) {
    try { i.close(); c.close(); } catch (IOException e) { } catch (SQLException e) { }
  }
  void b(InputStream i) {
    try { i.close(); i.read(); } catch (FileNotFoundException e) { } catch (IOException e) { }
  }
  void b2(InputStream i) {
    try { i.close(); i.read(); } catch (FileNotFoundException e) { } catch (IOException e) { i.hashCode(); }
  }
  void b3(InputStream i) {
    try { i.close(); i.read(); } catch (FileNotFoundException e) { i.hashCode(); } catch (IOException e) { }
  }
  void b4(InputStream i) {
    try { i.close(); i.read(); } catch (IllegalStateException e) { } catch (IOException e) { }
  }
  void b5(InputStream i) {
    try { i.close(); i.read(); } catch (IOException e) { } catch (IllegalStateException e) { }
  }
  void b6(InputStream i) {
    try { i.close(); i.read(); } catch (IOException e) { } catch (RuntimeException e) { throw e; }
  }
  void b7(InputStream i) {
    try { i.close(); i.read(); } catch (IOException e) { } catch (Exception e) { }
  }
  void b8(InputStream i) {
    try { i.close(); i.read(); }
    catch (IOException e) { }
    catch (Exception e) { i.hashCode(); }
  }
  void b9(InputStream i) {
    try { i.close(); i.read(); i.read(); i.hashCode(); }
    catch (IOException e) { }
    catch (Exception e) { i.hashCode(); }
  }
  void bb(InputStream i) {
    try { i.close(); i.read(); } catch (IOException e) { }
  }
  void bc(Object i) {
    try { i.wait(); i.wait(); } catch (Exception e) { } catch (Error e) { }
  }
  void bd(Object i) {
    try { i.wait(); i.wait(); } catch (Error e) { } catch (Exception e) { }
  }
  void be(Object i) {
    try { i.wait(); i.wait(); } catch (Exception e) { } catch (Throwable e) { i.hashCode(); }
    i.hashCode();
  }
}
