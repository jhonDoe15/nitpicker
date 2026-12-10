package p.i;

public class X {
    static boolean equals(String a, String b) {
        return false;
    }

    public static boolean m1(boolean c, String s, String t) {
        if (c) {
            if (s == t) {
                return true;
            }
            return false;
        } else {
            return s.equals(t);
        }
    }

    public static boolean m2(boolean c, String s, String t) {
        for (int i = 0; i < 3; i++) {
            if (c) {
                s.equals(t);
            }
            if (s == t) {
                return true;
            }
        }
        return false;
    }

    public static boolean m3(String s, String t) {
        if (s == t) {
            return true;
        }
        Runnable r = () -> s.equals(t);
        return false;
    }

    public boolean m4(String s, String t) {
        if (s == t) {
            return true;
        }
        return this.equals(s);
    }

    public static boolean m5(String s, String t) {
        if (s == t) {
            return true;
        }
        return equals(s, t);
    }

    public static boolean m6(String s, String t, String u) {
        boolean a = s == t;
        boolean b = s.equals(u);
        return t == u;
    }

    public static boolean m7(String s, String t) {
        if (s == t) {
            return true;
        }
        return new StringBuilder(s).equals(t);
    }

    public static boolean m8(String s, String t) {
        if (s == t) {
            return true;
        }
        throw new IllegalStateException(String.valueOf(s.equals(t)));
    }

    public static boolean m9(boolean c, String s, String t) {
        if (c) {
            return s.equals(t);
        }
        if (s == t) {
            return true;
        }
        return false;
    }

    public static boolean m10(String s, String t) {
        return s == t || s.contentEquals(t);
    }

    public static boolean m11(String s, String t) {
        return s == t || s != null && s.equals(t);
    }
}
