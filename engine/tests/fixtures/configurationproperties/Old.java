import javax.validation.constraints.NotBlank;
import org.springframework.boot.context.properties.ConfigurationProperties;

@ConfigurationProperties("old")
class BootOne {
    @NotBlank
    private String name;
}
