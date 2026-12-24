package s;

class Overloads {
    static void take(Integer value) {}

    @Deprecated
    static void take(String value) {}
}

class Shadowed {
    private Integer name;

    void inside(Object o) {
        if (o instanceof String name) {
            Overloads.take(name);
        }
        Overloads.take(name);
    }

    void otherwise(Object o) {
        if (o instanceof String name) {
            Overloads.take(name);
        } else {
            Overloads.take(name);
        }
    }

    void after(Object o) {
        if (!(o instanceof String name)) {
            Overloads.take(name);
            return;
        }
        Overloads.take(name);
    }

    void condition(Object o, boolean flag) {
        boolean both = o instanceof String name && test(name);
        boolean either = !(o instanceof String name) || test(name);
        Overloads.take(name);
        Object one = o instanceof String name ? kept(name) : kept(name);
        while (!(o instanceof String name)) {
            Overloads.take(name);
        }
        Overloads.take(name);
    }

    void loop(Object o) {
        while (!(o instanceof String name)) {
            if (o == null) break;
        }
        Overloads.take(name);
        for (; o instanceof String name; Overloads.take(name)) {
            Overloads.take(name);
        }
    }

    void fieldOfThis(Object o) {
        if (o instanceof String name) {
            Overloads.take(this.name);
        }
    }

    static boolean test(Integer value) { return true; }

    @Deprecated
    static boolean test(String value) { return true; }

    static Object kept(Integer value) { return value; }

    @Deprecated
    static Object kept(String value) { return value; }
}
