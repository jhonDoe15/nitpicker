package sample.shapes;

class Strings {
    String longOne =
            "The quick brown fox jumps over the lazy dog, and then the lazy dog jumps over the"
                + " quick brown fox again";
    String joined =
            "The quick brown fox jumps over the lazy dog, and then the lazy dog jumps over the"
                + " quick brown fox again\n"
                + "ends"
                    + name;
    String block =
            """
            first
              second \
            third\tfourth
            """;
    String nested =
            call(
                    """
                    a
                    b\
                    """,
                    "A literal that is long enough to be split over lines in an argument of a call,"
                        + " which is indented more");
    String words =
            "Averyveryveryveryveryveryveryveryveryveryveryveryveryveryveryveryveryverylongwordthatcannotbesplitanywhereatall";

    @Named(
            "A literal in an annotation that is long enough to be split over two lines when it is"
                + " formatted here")
    int x;
}
