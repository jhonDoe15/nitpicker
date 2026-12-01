package p;

class Binding {
    void run(Object o) {
        if (o instanceof String s) {
            s.length();
        }
        int a = (s).f.g;
        v.f.length = 1;
    }
}
