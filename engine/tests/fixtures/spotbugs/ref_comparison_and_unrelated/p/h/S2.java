package p.h;

import java.util.*;

public class S2 {
    String f = "a";
    static String sf;
    boolean init = f == sf.trim();
    static boolean sinit = sf == String.valueOf(1);

    {
        boolean x = f == sf.trim();
    }

    S2() {
    }

    S2(int i) {
    }

    enum E {
        A {
            boolean x(String p) {
                return p == sf;
            }
        };
    }

    public int fin(String p) {
        try {
            return 1;
        } finally {
            if (p == sf) {
                System.out.println();
            }
        }
    }

    public int tern(String p) {
        return p == sf ? 1 : 2;
    }

    public int sw(String p, int k) {
        return switch (k) {
            case 1 -> p == sf ? 1 : 0;
            default -> 2;
        };
    }

    public boolean rcNull(boolean c, Integer a, Integer b) {
        Integer x = c ? a : null;
        return x == b;
    }

    public boolean rcMerge(boolean c, Integer a, Long b, Integer d) {
        Object x = c ? a : b;
        return x == d;
    }

    public <T extends Number> boolean rcVar(T t, Integer i) {
        return t == i;
    }

    public boolean rcAfterEquals(Integer a, Integer b) {
        boolean e = a.equals(b);
        return a == b;
    }

    public boolean rcTwo(Integer a, Integer b) {
        return a == b || a != b;
    }

    public boolean ecTwo(Object a, Object b) {
        return (Thread) a == (Object) (StringBuilder) b || (Thread) a != (Object) (StringBuilder) b;
    }

    public boolean ecMerged(boolean c, Object a, Object b) {
        Object x = c ? new ArrayList<String>() : new LinkedList<String>();
        return x == (Object) new HashMap<String, String>();
    }

    public boolean ecLocal(Object b) {
        Object x = new ArrayList<String>();
        x = new HashSet<String>();
        return x == (Object) new HashMap<String, String>();
    }

    public boolean ecField(Object b) {
        return f == (Object) new HashMap<String, String>();
    }

    public boolean nullArgTwice(Object a) {
        return a.equals(null) && a.equals(null);
    }

    public boolean nullArgLambda(Object a) {
        Runnable r = () -> a.equals(null);
        return true;
    }

    public boolean charBox(Character a, Character b) {
        return a == b;
    }

    public boolean loopDyn(List<String> l) {
        String s = "x";
        for (String t : l) {
            s = s.trim();
        }
        return s == sf;
    }

    public boolean loopParam(String p, List<String> l) {
        for (String t : l) {
            if (p == t) {
                return true;
            }
            p = t;
        }
        return false;
    }
}
