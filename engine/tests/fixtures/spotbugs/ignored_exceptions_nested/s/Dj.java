package s;
import java.io.*;
import java.net.*;
class Dj { boolean stop; InputStream in;
  void f01(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
if (stop) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
System.gc();
}
  void f02(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
while (stop) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
System.gc();
}
  void f03(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
System.gc();
try {
i.read();
return;
} catch (IllegalArgumentException a) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
System.gc();
}
  void f04(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
synchronized (this) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
System.gc();
}
  void f05(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
Runnable r = () -> {
try { in.read(); } catch (IOException x) {}
System.gc();
};
r.run();
}
System.gc();
}
  void f06(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try {
System.gc();
try { i.read(); } catch (IOException x) {}
System.gc();
} finally {
System.gc();
}
System.gc();
}
System.gc();
}
  void f07(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try {
System.gc();
} finally {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
System.gc();
}
  void f08(InputStream i, URL u) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
System.gc();
} finally {
System.gc();
}
System.gc();
}
  void f09(InputStream i, URL u) throws Exception {
try {
i.read();
return;
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
System.gc();
} finally {
System.gc();
}
System.gc();
}
  String f10(InputStream i, URL u) throws Exception {
try {
i.read();
return null;
} catch (IllegalStateException e) {
System.gc();
try { i.read(); } catch (IOException x) {}
return null;
}
}
  String f11(InputStream i, URL u) throws Exception {
System.gc();
try { i.read(); } catch (IOException x) {}
return null;
}
  String f12(InputStream i, URL u) throws Exception {
try {
return u.getFile();
} finally {
System.gc();
try { i.read(); } catch (IOException x) {}
}
}
  String f13(InputStream i, URL u) throws Exception {
if (stop) { return null; }
try { i.read(); } catch (IOException x) {}
return null;
}
  String f14(InputStream i, URL u) throws Exception {
try {
if (stop) {
return null;
}
i.read();
throw new IOException();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
return null;
}
}
  String f15(InputStream i, URL u) throws Exception {
try {
switch (i.read()) { case 1: return null; default: return null; }
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
return null;
}
}
  String g01(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
String s = q.toString();
if (s != null) {
return s;
}
} catch (IOException x) {}
return null;
}
  String g02(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
String s = q.toString();
if (stop) {
return s;
}
} catch (IOException x) {}
return null;
}
  String g03(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
String s = q.toString();
if (stop) {
return s;
}
q.read();
} catch (IOException x) {}
return null;
}
  String g04(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
String s = q.toString();
if (s != null) {
return s;
}
if (stop) q.read();
} catch (IOException x) {}
return null;
}
  String g05(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
q.read();
} catch (IOException x) {}
return null;
}
  String g06(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
return null;
} catch (IOException x) {}
return null;
}
  String g07(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
while (q.read() > 0) {
if (stop) return null;
}
} catch (IOException x) {}
return null;
}
  String g08(InputStream i, URL u) throws Exception {
try (InputStream q = new FileInputStream("a")) {
if (stop) return null;
} catch (IOException x) {}
return null;
}
  String g09(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
if (stop) return null;
q.read();
} catch (Exception x) {}
return null;
}
  String g10(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream(); InputStream p = u.openStream()) {
if (stop) return null;
q.read();
} catch (IOException x) {}
return null;
}
  String g11(InputStream i, URL u) throws Exception {
try (InputStream q = u.openStream()) {
if (stop) return null;
synchronized (this) { q.read(); }
} catch (IOException x) {}
return null;
}
}
