package s;

import static s.Holder.name;

class Holder {
    static Integer name;
}

class Statics {
    void imported(Object o) {
        if (o instanceof String name) {
            Overloads.take(name);
        }
        Overloads.take(name);
    }
}

class Ends {
    private Integer name;

    void rules(Object o, int number) {
        if (!(o instanceof String name)) {
            switch (number) {
                case 1 -> throw new IllegalStateException();
                default -> { return; }
            }
        }
        Overloads.take(name);
    }

    void left(Object o, int number) {
        if (!(o instanceof String name)) {
            switch (number) {
                case 1: break;
                default: return;
            }
        }
        Overloads.take(name);
    }

    void groups(Object o, int number) {
        if (!(o instanceof String name)) {
            switch (number) {
                case 1:
                default: return;
            }
        }
        Overloads.take(name);
    }

    void repeated(Object o, boolean flag) {
        if (!(o instanceof String name)) {
            do { return; } while (flag);
        }
        Overloads.take(name);
    }

    void labelled(Object o, boolean flag) {
        if (!(o instanceof String name)) {
            out: {
                if (flag) break out;
                return;
            }
        }
        Overloads.take(name);
    }
}
