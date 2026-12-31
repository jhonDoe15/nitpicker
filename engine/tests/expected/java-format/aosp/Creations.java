class Creations {
    Key<Q> a =
            new @B(
                            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
                            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
                            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
                    Key<
                    Q>() {};
    Key<Q> b =
            new @B(
                            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
                            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
                            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
                    a
                    .b.Key() {};
    Key<Q> c =
            new @B(C // why
                    ) Key<
                    Q>(1) {};
    Key<Q> d =
            new @B(C) @D(aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
                    Key<
                    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa>(1);
}
