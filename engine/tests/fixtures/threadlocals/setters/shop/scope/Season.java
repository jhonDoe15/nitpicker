package shop.scope;

/** Runs at the start and at the end of every request: resets the per-request values through their setters. */
final class Season {
    private Season() {
    }

    static void open(Acorn acorn, Rake rake) {
        close();
        Acorn.sow(acorn);
        Rake.clasp(rake);
        Hose.couple("wide");
        Almanac.jot("dawn");
    }

    static void close() {
        Acorn.sow(null);
        Hose.couple(null);
        Compost.mulch(null);
    }
}
