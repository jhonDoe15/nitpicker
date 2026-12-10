package p.f;

public class W {
    public static boolean a(String str, String t) {
        if (str == t) {
            return true;
        }
        return str.equals(t);
    }

    public static boolean b(String str, String t) {
        if (str == t) {
            return true;
        }
        return false;
    }

    public static boolean c(String str, String t, String u) {
        if (str == t) {
            return true;
        }
        return str.equals(u);
    }

    public static boolean d(String str, String t) {
        if (str == t) {
            return true;
        }
        return t.equals(str);
    }

    public static boolean e(String str, String t) {
        if (str == t) {
            return true;
        }
        return str.equalsIgnoreCase(t);
    }

    public static boolean f(String str, String t) {
        boolean x = str.equals("z");
        return str == t;
    }

    public static boolean g(String str, String t) {
        if (str == t) {
            return true;
        }
        return java.util.Objects.equals(str, t);
    }

    public static int h(String str, String t) {
        if (str == t) {
            return 0;
        }
        return str.compareTo(t);
    }

    public boolean i(Integer x, Integer y) {
        if (x == y) {
            return true;
        }
        return x.equals(y);
    }

    public boolean j(Object x, Object y) {
        if ((Object) (Thread) x == (Object) (StringBuilder) y) {
            return true;
        }
        return x.equals(y);
    }

    public static boolean k(String str, String t) {
        if (str == t) {
            return true;
        }
        if (str == null) {
            return false;
        }
        return str.length() == t.length() && str.equals(t.trim());
    }
}
