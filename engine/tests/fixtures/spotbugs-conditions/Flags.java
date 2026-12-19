class Flags {
    boolean field;

    boolean test(boolean a, boolean b, int n) {
        if (a = true) use();
        if (a = false) use();
        if (!(a = true)) use();
        if (b && (a = false)) use();
        if ((a = true) || (b = false)) use();
        if ((a = false) == false) use();
        if (a = 1 == 1) use();
        if (a = b) use();
        if (field = true) use();
        if (this.field = false) use();
        if ((a = true) == b) use();
        if ((a = true) == true) use();
        if ((a = true) & b) use();
        if (a = !b) use();
        if (a = n > 0) use();
        boolean plain = (a = true);
        boolean choice = (a = false) ? b : plain;
        while (a = true) use();
        do {
            use();
        } while (b = false);
        for (; a = false; ) use();
        return a = true;
    }

    void repeat(boolean a) {
        for (; a = false; ) use();
    }

    void nested(boolean a, boolean b) {
        if (a = true) {
            if (b = false) use();
        }
        if (a = false) use();
    }

    void boxed(Boolean a) {
        if (a = true) use();
    }

    void use() {}
}
