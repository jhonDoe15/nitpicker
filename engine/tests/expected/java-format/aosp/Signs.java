/** Uses {@link List}. */
import java.util.List;

class Signs {
    // ends with a space that does not break:
    int größe = f(/* größe= */ 1, /* naïve= */ 2);
    double a = 0x1.8p1 + 0x1.fffffffffffffP+1023 + 0xE_Fp-3;
    String s =
            "a no-break space is a place to break a line, as every other one is, lorem ipsum dolor"
                + " sit amet";
    String t = "a\ttab		counts up to the next stop			a			b			c";
    String u =
            f(1)
                    +
"""
    first
 second
""";
}
