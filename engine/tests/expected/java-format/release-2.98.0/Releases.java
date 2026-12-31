class Releases {
    /// See
    /// https://example.com/a/very/long/link/that/cannot/be/broken/anywhere/because/it/holds/no/space/at/all/in/it.html
    //// four slashes in front of a comment that is so long that it has to be broken into two lines of one hundred and
    //// twenty columns
    /// markdown without a space, long enough to be broken into two lines, since it goes on and on and on until the line
    /// is full
    // two slashes in front of a comment that is so long that it has to be broken into two lines of one hundred and
    // twenty columns
    //////////////////////////////////////////////////////////////////////////////////////////////////////////////////////////////
    int size =
            switch (kind) {
                case SMALL -> 1;
                case LARGE -> 2;
                default -> throw new IllegalStateException();
            };

    private static final Map<String, List<Integer>> NAMES_THAT_ARE_LONG =
            switch (firstOf(kinds)) {
                case A, B -> Map.of();
                default -> Map.of("a", List.of(1));
            };

    void run() {
        ImmutableListMultimap<SomeVeryLongTypeName, AnotherVeryLongTypeName> aNameThatFillsTheRestOfTheLineCompletely =
                switch (kind) {
                    default -> null;
                };
        var text =
                switch (kind) {
                    case SMALL -> "small"; // behind the rule

                    case LARGE -> {
                        yield "large";
                    }
                    // before the last

                    default -> call("""
                        a
                        """, 1);
                    // the end
                };
        value = switch (kind) {
            default -> 1;
        };
        int
                first =
                        switch (kind) {
                            default -> 1;
                        },
                second =
                        switch (kind) {
                            default -> 2;
                        };
        Object nested =
                switch (kind) {
                    case A ->
                        switch (other) {
                            case B -> 1;
                            default -> 2;
                        };
                    default -> 3;
                };
    }
}
