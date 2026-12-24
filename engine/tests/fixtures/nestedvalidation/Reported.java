import jakarta.validation.Valid;
import jakarta.validation.constraints.*;
import java.util.List;

@RestController
class Api {
    void create(@Valid Order order) {}
}

record Order(@NotNull Address address, List<Line> lines, @Valid Wrapper wrapper) {}

record Address(@NotBlank String street) {}

record Line(@Positive int quantity) {}

class Wrapper {
    private Inner inner;
}

class Inner {
    @NotBlank
    private String name;
}

@RestController
class Renamed {
    void create(@Valid Profile profile) {}
}

class Base {
    @JsonProperty("home")
    private Address address;
}

class Profile extends Base {}
