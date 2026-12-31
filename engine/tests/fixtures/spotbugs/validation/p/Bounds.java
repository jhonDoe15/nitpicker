package p;

import javax.validation.constraints.Pattern;

public class Bounds {
    static final String NESTED = "([a-z]+)*";
    @Pattern(regexp = "((a)+)+")
    String doubled;
    @Pattern(regexp = NESTED)
    String named;
    @Pattern(regexp = "[a-z]+")
    String plain;
    @Pattern(regexp = "(a+)+b")
    String skipped;

    void taken(@Pattern(regexp = "((a)+)+") String value) {
    }
}
