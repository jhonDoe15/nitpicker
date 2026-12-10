package p;

public class L {
    String f;
    int n;
    void log(Object o) {}
    private void plog(Object o) {}
    int d1() { if (f != null) { n++; } return f.length(); }
    int d2() { if (f != null) { plog(1); } return f.length(); }
    int d3() { if (f != null) { System.out.println(); } return f.length(); }
    int d4() { if (f != null) { log(1); } return f.length(); }
    int d5(boolean b) { if (b) { log(1); } if (f != null) { n++; } return f.length(); }
    int d6() { if (f != null) { n++; } log(1); return f.length(); }
    int d7() { if (f == null) { n++; } return f.length(); }
    int d8() { if (f == null) { log(1); } return f.length(); }
    int d9() { if (f != null) { n++; } else { log(1); } return f.length(); }
}
