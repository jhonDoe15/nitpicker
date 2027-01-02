package s;
import java.io.*;
class Di { boolean stop;
  void e01(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
throw e; }
System.gc();
}
  void e02(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}



throw e;
}
System.gc();
}
  void e03(InputStream i) throws Exception {
if (stop) {
i.read();
} else {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
  void e04(InputStream i) throws Exception {
if (stop) {
i.read();
} else {
try { i.read(); } catch (IOException x) {}
System.gc();
}
}
  void e05(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
System.gc();
System.gc();
try { i.read(); } catch (IOException x) {}
System.gc();
System.gc();
System.gc();
}
System.gc();
}
  void e06(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
throw e;
}
}
  void e07(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
System.gc();
}
try { i.read(); } catch (IOException x) {}
System.gc();
}
  void e08(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
throw e;
} finally {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
  void e09(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
i.read();
i.read();
throw e;
} catch (IllegalArgumentException e) {
try { i.read(); } catch (IOException x) {}
throw e;
}
System.gc();
}
  void e10(InputStream i) throws Exception {
try {
i.read();
return;
} catch (IllegalStateException e) {
System.gc();
} catch (IllegalArgumentException e) {
try { i.read(); } catch (IOException x) {}
throw e;
}
System.gc();
}
  void e11(InputStream i) throws Exception {
try {
i.read();
if (stop) return;
throw new IOException();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
throw e;
}
}
  void e12(InputStream i) throws Exception {
try {
i.read();
return;
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
}
System.gc();
}
  void e13(InputStream i) throws Exception {
try {
i.read();
return;
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
  void e14(InputStream i) throws Exception {
while (stop) {
try {
i.read();
return;
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
System.gc();
}
}
  void e15(InputStream i) throws Exception {
while (stop) {
try {
i.read();
} catch (IllegalStateException e) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
}
}
  void e16(InputStream i) throws Exception {
synchronized (this) {
try { i.read(); } catch (IOException x) {}
System.gc();
}
}
  void e17(InputStream i) throws Exception {
try {
i.read();
} catch (IllegalStateException e) {
try { i.read(); i.read(); i.read(); } catch (IOException x) {}
throw e;
}
System.gc();
}
  void e18(InputStream i) throws Exception {
try {
i.read(); } catch (IllegalStateException e) { try { i.read(); } catch (IOException x) {}
throw e;
}
System.gc();
}
}
