import jakarta.validation.constraints.*;
import org.springframework.boot.context.properties.ConfigurationProperties;

@ConfigurationProperties("jwt")
class Secret {
    @NotBlank
    private String secret;
}

@ConfigurationProperties(prefix = "shop")
record Shop(@jakarta.validation.constraints.Min(1) int pageSize) {}

@org.springframework.boot.context.properties.ConfigurationProperties("mail")
class Mail {
    private String from;

    @NotNull
    String getFrom() {
        return from;
    }
}
