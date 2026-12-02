package p;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

public class A {
    public void list() {
        List<String> a = new ArrayList<>();
        a.add("x");
        a.add("y");
    }

    public void map() {
        Map<String, Integer> m = new HashMap<>();
        m.put("a", 1);
    }

    public void builder() {
        StringBuilder b = new StringBuilder();
        b.append("x");
        b.append(1);
    }

    public int builderRead() {
        StringBuilder b = new StringBuilder();
        b.append("x");
        return b.length();
    }

    public int array() {
        int[] a = new int[3];
        a[0] = 1;
        return 1;
    }

    public void arrayRead() {
        int[] a = new int[3];
        a[0] = 1;
        use(a[0]);
    }

    public boolean usedResult() {
        List<String> a = new ArrayList<>();
        return a.add("x");
    }

    public void passed() {
        List<String> a = new ArrayList<>();
        a.add("x");
        use(a);
    }

    public void size() {
        List<String> a = new ArrayList<>();
        a.add("x");
        use(a.size());
    }

    public void set() {
        Set<String> s = new HashSet<>();
        s.add("x");
    }

    public int linked() {
        LinkedList<String> s = new LinkedList<>();
        s.addFirst("x");
        return 1;
    }

    public int twoArrays() {
        String[] a = new String[2];
        a[0] = "x";
        a[1] = "y";
        return 1;
    }

    public int multi() {
        int[][] a = new int[2][2];
        a[0][0] = 1;
        return 1;
    }

    public int literal() {
        int[] a = {1, 2};
        a[0] = 3;
        return 1;
    }

    public void tree() {
        TreeMap<String, String> a = new TreeMap<>();
        a.put("a", "b");
    }

    public void conditional(boolean c) {
        List<String> a = new ArrayList<>();
        if (c) {
            a.add("x");
        }
    }

    public void loop() {
        List<String> a = new ArrayList<>();
        for (int i = 0; i < 3; i++) {
            a.add("x");
        }
    }

    public int readByClear() {
        List<String> a = new ArrayList<>();
        a.add("x");
        a.clear();
        return 1;
    }

    private List<String> field;

    public void stored() {
        List<String> a = new ArrayList<>();
        a.add("x");
        this.field = a;
        use(this.field);
    }

    public void lambda() {
        List<String> a = new ArrayList<>();
        a.add("x");
        Runnable r = () -> a.add("y");
        r.run();
    }

    public void resultTested() {
        Set<String> a = new HashSet<>();
        if (a.add("x")) {
            use(1);
        }
    }

    public void iterated() {
        List<String> a = new ArrayList<>();
        a.add("x");
        for (String s : a) {
            use(s);
        }
    }

    public int reassigned(boolean c) {
        List<String> a = new ArrayList<>();
        if (c) {
            a = new LinkedList<>();
        }
        a.add("x");
        return 1;
    }

    private void use(Object o) {
    }
}
