import jakarta.validation.constraints.NotBlank;
import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.validation.annotation.Validated;

@Validated
@ConfigurationProperties("a")
class Checked {
    @NotBlank
    private String name;
}

@ConfigurationProperties("b")
class Unconstrained {
    private String name;
}

@ConfigurationProperties("c")
class Outer {
    @ConfigurationProperties("d")
    static class Inner {
        @NotBlank
        private String name;
    }
}

class NotProperties {
    @NotBlank
    private String name;
}

@ConfigurationProperties("e")
class Lombok {
    @lombok.NonNull
    private String name;
}
