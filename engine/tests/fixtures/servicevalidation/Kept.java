import jakarta.validation.constraints.*;
import org.springframework.stereotype.Controller;
import org.springframework.stereotype.Service;
import org.springframework.validation.annotation.Validated;

@Validated
@Service
class Checked {
    void place(@NotBlank String customer) {}
}

@Validated
interface Contract {
    void place(String customer);
}

@Service
class Implementation implements Contract {
    public void place(@NotBlank String customer) {}
}

@Service
class Quiet {
    private void helper(@NotBlank String text) {}

    static void shared(@NotBlank String text) {}

    void plain(String text) {}
}

@Controller
class Pages {
    void show(@NotBlank String id) {}
}

class NotABean {
    void place(@NotBlank String customer) {}
}

@Service
class Nullness {
    void place(@org.jetbrains.annotations.NotNull String customer) {}
}

@Service
class Documented {
    void convert(@NotNull String source) {}
}

@Service
class ByHand {
    void close(@NotEmpty String device) {
        Validator.notEmpty(device, "device");
    }

    void rename(@NotBlank String name) {
        if (name == null || name.isBlank()) {
            throw new IllegalArgumentException("name");
        }
    }

    void move(@Positive Integer steps) {
        Objects.requireNonNull(steps);
    }
}

@Service
class Overriding implements Plain {
    @Override
    public void place(@NotBlank String customer) {}
}

interface Plain {
    void place(String customer);
}
