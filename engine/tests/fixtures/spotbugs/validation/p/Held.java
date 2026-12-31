package p;

import javax.validation.constraints.Pattern;

public record Held(@Pattern(regexp = "((a)+)+b") String name) {
}
