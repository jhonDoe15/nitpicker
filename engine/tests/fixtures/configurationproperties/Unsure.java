import jakarta.validation.constraints.NotBlank;
import jakarta.validation.constraints.NotNull;
import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.validation.annotation.Validated;

@Validated
interface Marker {}

@ConfigurationProperties("f")
class ViaInterface implements Marker {
    @NotBlank
    private String name;
}

@ConfigurationProperties("g")
abstract class Base {
    @NotBlank
    private String name;
}

@ConfigurationProperties("h")
class Lookup {
    @NotNull
    String lookup(String key) {
        return key;
    }
}

@ConfigurationProperties("i")
class ByBean {
    @NotBlank
    private String name;
}

class Beans {
    @Bean
    @Validated
    ByBean byBean() {
        return new ByBean();
    }
}
