package p;
import java.util.*;
import org.jspecify.annotations.Nullable;
public class A {
  static final int K = 3;
  static final long LK = 3L;
  static final char CK = 'a';
  static final String SK = "s";
  void f(Map<Integer, @Nullable String> mi, Map<Long, @Nullable String> ml, Map<String, @Nullable String> ms, Map<Character, @Nullable String> mc, int i, long l, char c, short sh, byte by, boolean z) {
    if (mi.get(-1) != null) mi.get(-1).length();
    if (ml.get(-1L) != null) ml.get(-1L).length();
    if (mi.get(0x10) != null) mi.get(0x10).length();
    if (mi.get(K) != null) mi.get(K).length();
    if (ml.get(LK) != null) ml.get(LK).length();
    if (mc.get(CK) != null) mc.get(CK).length();
    if (mi.get(sh) != null) mi.get(sh).length();
    if (mi.get(by) != null) mi.get(by).length();
    if (mi.get(c) != null) mi.get(c).length();
    if (mi.get((int) c) != null) mi.get((int) c).length();
    if (mi.get((int) sh) != null) mi.get((int) sh).length();
    if (ml.get((long) i) != null) ml.get((long) i).length();
    if (ml.get(l) != null) ml.get(l).length();
    if (ml.get(i) != null) ml.get(i).length();
    if (mi.get(i) != null) mi.get(i).length();
    if (mi.get((i)) != null) mi.get((i)).length();
    if (mi.get(i << 1) != null) mi.get(i << 1).length();
    if (mi.get(true ? i : 1) != null) mi.get(true ? i : 1).length();
    if (mi.get(K + 1) != null) mi.get(K + 1).length();
    if (ms.get(SK) != null) ms.get(SK).length();
    if (ms.get("a" + i) != null) ms.get("a" + i).length();
    if (ms.get(String.valueOf(i)) != null) ms.get(String.valueOf(i)).length();
    if (mi.get(Integer.valueOf(i)) != null) mi.get(Integer.valueOf(i)).length();
    if (ml.get(Long.valueOf(l)) != null) ml.get(Long.valueOf(l)).length();
    if (ml.get(Long.valueOf(i)) != null) ml.get(Long.valueOf(i)).length();
    if (mi.get(Integer.valueOf("1")) != null) mi.get(Integer.valueOf("1")).length();
    if (mi.get(i++) != null) mi.get(i++).length();
  }
}
