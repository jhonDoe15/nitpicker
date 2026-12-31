package sample.shapes;

class Statements {
    void all() throws Exception {
        if (a) b();
        else if (c) {
            d();
        } else e();
        if (a) {}
        for (int i = 0, j = 1; i < 10; i++, j--) {
            continue;
        }
        for (; ; ) break;
        for (final String s : strings) print(s);
        while (true) {}
        do {
            x();
        } while (y);
        outer:
        for (Object o : os) {
            break outer;
        }
        try (Reader in = open();
                Writer out = create(in)) {
            copy(in, out);
        } catch (IOException | IllegalStateException e) {
            throw e;
        } finally {
            done();
        }
        try {
            x();
        } catch (final Exception e) {
        }
        synchronized (this) {
            notify();
        }
        switch (kind) {
            case 1:
            case 2:
                x();
                break;
            default:
                y();
        }
        switch (kind) {
            case 1 -> x();
            case 2 -> {
                y();
            }
            default -> throw new X();
        }
        assert x > 0 : "positive";
        ;
        ;
        final int count = 1;
        var name = "x";
        class Local {}
        record Pair(int a, int b) {}
        if (firstConditionThatIsLong(argument)
                && secondConditionThatIsLong(argument)
                && thirdCondition(argument)) {
            return;
        }
        String[] names[] = null, others = {};

        int last;
    }
}
