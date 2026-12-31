class Switches {
    int rules(Object value) {
        int size =
                switch (value) {
                    case Integer i when i > 0 -> i;
                    case String s -> {
                        yield s.length();
                    }
                    case null, default ->
                            throw new IllegalStateException(
                                    "an unexpected value was given to this method, namely: "
                                            + value);
                };
        switch (value) {
            case Point(int x, int y) -> print(x, y);
            case A a -> {}
            default -> {}
        }
        switch (size) {
            case 1:
            case 2:
                print(1);
                break;
            case 3, 4:
                {
                    print(3);
                }
            default:
                break;
        }
        return switch (size) {
            case 1 ->
                    someObject
                            .computeSomething(firstArgument, secondArgument)
                            .andThen(thirdArgument)
                            .andFinally(four);
            default -> 0;
        };
    }

    void blocks() {
        call(
                """
                first
                  second
                """,
                1);
        String text =
                """
                one \
                two
                """
                        .formatted(a, b);
        assertThat(result)
                .isEqualTo(
                        """
                        {"a": 1}
                        """);
        query.run(
                first,
                """
                tabbed
                """);
    }

    void statements() throws Exception {
        try (InputStream in = open();
                OutputStream out =
                        create(
                                aLongFileName,
                                anotherLongFileName,
                                yetAnotherLongFileName,
                                anOptionForIt)) {
            copy(in, out);
        } catch (IOException | IllegalStateException e) {
            throw e;
        } finally {
            done();
        }
        try (var one = open()) {}
        for (int i = 0, n = 10; i < n; i++) sum += i;
        for (Map.Entry<String, List<String>> entry :
                someMapWithALongName.entrySet().stream().sorted(comparing).toList().reversed()) {}
        if (a) b();
        else if (c) {
            d();
        } else {
        }
        if (firstConditionWithAVeryLongName(argument)
                || secondConditionWithAVeryLongName(argument) && !thirdConditionWithALongName) {
            x();
        }
        while (!done) {}
        do {
            step();
        } while (more);
        synchronized (this) {
            x++;
        }
        assert size > 0
                : "a message for the assertion that is long enough that it does not fit on the line"
                      + " with the "
                        + size;
        label:
        for (; ; ) {
            continue label;
        }
        new Thread() {
            @Override
            public void run() {}
        }.start();
        int shifted = (int) (value >>> 3) & 0xFF | ~mask ^ -1;
        Object cast = (Comparable<String> & Serializable) (left, right) -> left.compareTo(right);
        // a comment that is longer than the style's one hundred and twenty columns, so that it is
        // wrapped by the formatter in both
        /* block
         * comment */
        call(
                /* inline= */ true, // after the first
                other);
    }
}
