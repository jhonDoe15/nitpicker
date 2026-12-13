package p;
import java.util.*;
import org.jspecify.annotations.Nullable;
public class A {
  void sink(Object o) {}
  void f(Map<Byte, @Nullable String> mb, Map<Short, @Nullable String> ms, Map<Character, @Nullable String> mc, Map<Boolean, @Nullable String> mz, Map<Integer, @Nullable String> mi, Map<Long, @Nullable String> ml, Map<Float, @Nullable String> mf, Map<Double, @Nullable String> md) {
    byte b = 1; short s = 2; char c = 'a'; boolean z = true; int i = 1; long l = 1; float fl = 1; double d = 1;
    if (mb.get(b) != null) sink(mb.get(b).length() > 0);
    if (mb.get((byte) 1) != null) mb.get((byte) 1).length();
    if (ms.get(s) != null) ms.get(s).length();
    if (mc.get(c) != null) mc.get(c).length();
    if (mc.get('a') != null) mc.get('a').length();
    if (mz.get(z) != null) mz.get(z).length();
    if (mz.get(true) != null) mz.get(true).length();
    if (mi.get(i) != null) mi.get(i).length();
    if (mi.get(1) != null) mi.get(1).length();
    if (ml.get(l) != null) ml.get(l).length();
    if (ml.get(1L) != null) ml.get(1L).length();
    if (mf.get(fl) != null) mf.get(fl).length();
    if (md.get(d) != null) md.get(d).length();
    if (mi.get(Integer.valueOf(3)) != null) mi.get(Integer.valueOf(3)).length();
    if (ms.get(Short.valueOf((short)3)) != null) ms.get(Short.valueOf((short)3)).length();
    if (mc.get(Character.valueOf('c')) != null) mc.get(Character.valueOf('c')).length();
    if (mz.get(Boolean.TRUE) != null) mz.get(Boolean.TRUE).length();
    if (mb.get(Byte.valueOf((byte)1)) != null) mb.get(Byte.valueOf((byte)1)).length();
    char cc = 'x';
    if (mi.get(cc) != null) mi.get(cc).length();
    if (mi.get((int) cc) != null) mi.get((int) cc).length();
    if (ml.get(i + 1L) != null) ml.get(i + 1L).length();
    if (mi.get(i + 1) != null) mi.get(i + 1).length();
    if (mi.get(-1) != null) mi.get(-1).length();
    if (mi.get(+1) != null) mi.get(+1).length();
  }
}
