import java.util.List;
class Loops {
  String field = "";
  void use(Object value) {}
    String p1(List<List<String>> gs) {
        String s = "";
        outer: for (List<String> g : gs) { for (String p : g) { if (p.isEmpty()) { 
            s += p;
            break outer; } } }
        return s;
    }
    String p2(List<String> ps) {
        String s = "";
        for (String p : ps) { if (p.isEmpty()) {
            s += p; // reported
            continue; }
            use(p); }
        return s;
    }
    String p4(List<String> ps) {
        String s = "";
        for (String p : ps) {
            s += p; // reported
            if (!p.isEmpty()) { continue; }
            break;
        }
        return s;
    }
    String p5(List<String> ps) {
        String s = "";
        for (String p : ps) {
            if (p.isEmpty())
                s += p;
            break;
        }
        return s;
    }
    String p6(List<String> ps) {
        String s = "";
        for (String p : ps) {
            if (p.isEmpty()) {
                if (p != null) {
                    s += p;
                }
                return s;
            }
        }
        return s;
    }
        void p7(List<String> ps) {
        for (String p : ps) {
            java.util.function.Supplier<String> r = new java.util.function.Supplier<>() { public String get() {
                field += p; // reported
                return field; } };
            use(r.get());
        }
    }
    String p8(List<String> ps) {
        String s = "";
        for (String p : ps) {
            try {
                s += p; // reported
                throw new IllegalStateException();
            } catch (IllegalStateException e) { use(e); }
        }
        return s;
    }
    String p9(List<String> ps) {
        String s = "";
        for (String p : ps) {
            try {
                s += p; // reported
                return s;
            } finally { if (p.isEmpty()) { continue; } }
        }
        return s;
    }
}
