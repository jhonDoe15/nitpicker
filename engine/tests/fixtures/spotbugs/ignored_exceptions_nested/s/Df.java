package s;
import java.io.*;
class Df { boolean stop; InputStream in; Df z; OutputStream out;
  void a02() throws Exception { }
  void b01() throws Exception {
try {
in.read();
System.gc();
} catch (Exception e) {
try {
this.a02();
} catch (Exception ex) {}
throw new IOException(e);
}
  }
  void b02() throws Exception {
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
System.gc();
}
  }
  void b03() throws Exception {
try {
in.read();
System.gc();
} catch (Exception e) {
try {
if (out != null) {
out.close();
}
this.a02();
} catch (Exception ex) {
}
throw new IOException(e);
}
  }
  void b04() throws Exception {
try {
if (out != null) {
out.close();
}
this.a02();
} catch (Exception ex) {}
System.gc();
  }
  void b05() throws Exception {
try {
this.a02();
} catch (Exception ex) {}
System.gc();
  }
  void b06() throws Exception {
try {
this.a02();
in.read();
} catch (Exception ex) {}
throw new IOException();
  }
  void b07() throws Exception {
try {
in.read();
System.gc();
} catch (Exception e) {
try {
this.a02();
this.a02();
this.a02();
} catch (Exception ex) {}
throw new IOException(e);
}
  }
  void b08() throws Exception {
try {
this.a02();
this.a02();
this.a02();
} catch (Exception ex) {}
System.gc();
  }
  void b09() throws Exception {
for (;;) {
try {
return;
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {
}
}
}
  }
  void b10() throws Exception {
for (;;) {
try {
in.read();
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {
}
}
}
  }
  void b11() throws Exception {
for (;;) {
try {
in.read();
return;
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {
}
}
System.gc();
}
  }
  void b12() throws Exception {
for (;;) {
try {
in.read();
return;
} catch (IllegalStateException e) {
try {
in.read(new byte[0], 1, 4);
} catch (IOException q) {
// x
}
}
}
  }
  void b13() throws Exception {
while (!stop) {
try {
in.read();
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {}
}
}
  }
  void b14() throws Exception {
while (!stop) {
try {
in.read();
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {
}
}
}
  }
  void b15() throws Exception {
while (!stop) {
try {
in.read();
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {}
} catch (IllegalArgumentException e) {
System.gc();
}
}
  }
  void b16() throws Exception {
try {
in.read();
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {}
} catch (IllegalArgumentException e) {
System.gc();
}
System.gc();
  }
  void b17() throws Exception {
try {
in.read();
} catch (IllegalStateException e) {
try {
in.read();
} catch (IOException q) {}
}
System.gc();
  }
  void b18() throws Exception {
while (!stop) {
try {
in.read(); if (stop) {
return;
}
} catch (IOException q) {
}
}
  }
  void b19() throws Exception {
while (!stop) {
try {
in.read(); in.read(); if (out != null) {
return;
}
} catch (IOException q) {
}
}
  }
}
