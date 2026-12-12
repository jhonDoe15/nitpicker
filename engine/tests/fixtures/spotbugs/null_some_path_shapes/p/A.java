package p;

import java.util.*;

public class A {
    String f;
    static String sf;

    int a1(String s) {
        if (s != null) {
            System.out.println("x");
        }
        return s.length();
    }

    int a2(String s) {
        if (s == null) {
            System.out.println("null");
        }
        return s.length();
    }

    int a3(String s, boolean b) {
        String t = b ? "x" : null;
        return t.length();
    }

    int a4(String s, String u) {
        if (s == null || u == null) {
            System.out.println("n");
        }
        return s.length();
    }

    int a5(String s, String u) {
        if (s != null && u != null) {
            System.out.println("n");
        }
        return s.length() + u.length();
    }

    int a6(String s) {
        try {
            if (s == null) {
                System.out.println("n");
            }
            return s.length();
        } catch (NullPointerException e) {
            return 0;
        }
    }

    int a7(String s) {
        try {
            if (s != null) {
                System.out.println("n");
            }
            return s.length();
        } catch (Exception e) {
            return 0;
        }
    }

    int a8(Object o) {
        if (o instanceof String) {
            System.out.println("n");
        }
        return o.hashCode();
    }

    int a9(Object o) {
        if (!(o instanceof String)) {
            return 0;
        }
        return o.hashCode();
    }

    int a10(Object o) {
        if (o instanceof String) {
            return 1;
        }
        return o.hashCode();
    }

    int a11(String s) {
        if (s == null) {
            throw new NullPointerException("s");
        }
        return s.length();
    }

    int a12(String s) {
        if (s == null) {
            System.out.println("a");
        }
        if (s == null) {
            throw new NullPointerException("s");
        }
        return s.length();
    }

    int a13(String s) {
        for (int i = 0; i < 2; i++) {
            if (s == null) {
                System.out.println("a");
            }
        }
        return s.length();
    }


    int a15(int k) {
        String s = null;
        switch (k) {
            case 1:
                s = "a";
                break;
            case 2:
                s = "b";
                break;
            default:
                break;
        }
        return s.length();
    }

    int a16(int k) {
        String s = null;
        switch (k) {
            case 1:
                s = "a";
                break;
            case 2:
                s = "b";
                break;
        }
        return s.length();
    }

    int a17(int k) {
        String s = null;
        switch (k) {
            case 1 -> s = "a";
            default -> s = null;
        }
        return s.length();
    }

    String a18(Map<String, String> m) {
        String v = m.get("a");
        return v.trim() + v.length();
    }

    String a19(Map<String, String> m, boolean b) {
        String v = m.get("a");
        if (b) {
            return v.trim();
        }
        return v.toString();
    }

    String a20(Map<String, String> m) {
        String v = m.get("a");
        return v.trim();
    }

    String a21(Map<String, String> m) {
        String v = m.get("a");
        if (v == null) {
            System.out.println();
        }
        return v.trim();
    }

    int a22(String s) {
        int n = 0;
        if (s != null) n++;
        return n + s.length();
    }

    int a23(String s) {
        String r = s != null ? s : null;
        return r.length();
    }

    int a24(String s) {
        String r = s == null ? "x" : s;
        if (s == null) r = null;
        return r.length();
    }

    int a25(String s) {
        if (s != null) {
        } else {
            s = null;
        }
        return s.length();
    }

    int a26(String s) {
        if (s != null) {
        } else {
            System.out.println();
        }
        return s.length();
    }
}
