package nullness;

import java.io.IOException;
import java.io.StringReader;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;

class Calls {
  static final VarHandle LONGS = MethodHandles.byteArrayViewVarHandle(long[].class, ByteOrder.LITTLE_ENDIAN);
  static final MethodHandle LENGTH = lengthHandle();

  static MethodHandle lengthHandle() {
    try {
      return MethodHandles.lookup().findVirtual(String.class, "length", java.lang.invoke.MethodType.methodType(int.class));
    } catch (ReflectiveOperationException e) {
      return null;
    }
  }

  long read(byte[] bytes, int at) {
    return (long) LONGS.get(bytes, at);
  }

  Object boxedRead(byte[] bytes, int at) {
    return (Long) LONGS.get(bytes, at);
  }

  int length(String text) throws Throwable {
    return (int) LENGTH.invokeExact(text);
  }

  Object plain(String text) throws Throwable {
    return LENGTH.invoke(text);
  }

  enum Mode {
    FAST,
    SLOW;

    static final Mode CURRENT;
    static final Mode SET = FAST;

    static {
      CURRENT = Boolean.getBoolean("slow") ? SLOW : FAST;
    }
  }

  Object current() {
    return Mode.CURRENT;
  }

  Object set() {
    return Mode.SET;
  }

  Object constant() {
    return Mode.FAST;
  }

  Object doForever(Object a, StringBuilder b) {
    found:
    do {
      if (b.length() > 3) {
        a.hashCode();
        break found;
      }
      b.append('x');
    } while (true);
    return a;
  }

  Object forForever(Object a, StringBuilder b) {
    for (;;) {
      if (b.length() > 3) {
        a.hashCode();
        break;
      }
      b.append('x');
    }
    return a;
  }

  Object forTrue(Object a, StringBuilder b) {
    for (; true; ) {
      if (b.length() > 3) {
        a.hashCode();
        break;
      }
      b.append('x');
    }
    return a;
  }

  Object whileTrue(Object a, StringBuilder b) {
    while (true) {
      if (b.length() > 3) {
        a.hashCode();
        break;
      }
      b.append('x');
    }
    return a;
  }

  Object closedInside(Object found) {
    try {
      try (StringReader reader = new StringReader("x")) {
        found = null;
        reader.read();
      }
      found = "";
      return found;
    } catch (IOException e) {
      return found;
    }
  }
}
