package p.g;

import java.util.*;

public class Y {
    public static boolean a(String s, String t, Integer i, Integer j) {
        if (s == t) {
            return true;
        }
        return i.equals(j);
    }

    public static boolean b(String s, String t, Object o) {
        if (s == t) {
            return true;
        }
        return o.equals(t);
    }

    public static boolean c(String s, String t, StringBuilder x, StringBuilder y) {
        if (s == t) {
            return true;
        }
        return Objects.equals(x, y);
    }

    public static boolean d(String s, String t, List<String> l) {
        if (s == t) {
            return true;
        }
        return l.equals(t);
    }

    public static boolean e(String s, String t) {
        if (s == t) {
            return true;
        }
        return ((Object) s).equals(t);
    }

    public static boolean f(String s, String t, int[] x) {
        if (s == t) {
            return true;
        }
        return Arrays.equals(x, x);
    }

    public static boolean g(Integer i, Integer j, String s, String t) {
        if (i == j) {
            return true;
        }
        return s.equals(t);
    }

    public static boolean h(String s, String t, Boolean x) {
        if (s == t) {
            return true;
        }
        return x.equals(t);
    }

    public static boolean k(String s, String t, Date x) {
        if (s == t) {
            return true;
        }
        return x.equals(t);
    }

    public static boolean m(String s, String t, Object o) {
        if (s == t) {
            return true;
        }
        return Objects.equals(o, o);
    }

    public static boolean n(String s, String t, Object o) {
        if (s == t) {
            return true;
        }
        return Objects.deepEquals(s, t);
    }

    public boolean q(Object a, Object b) {
        if ((Object) (Thread) a == (Object) (StringBuilder) b) {
            return true;
        }
        return a.equals(b);
    }
}
