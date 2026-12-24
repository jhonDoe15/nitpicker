import jakarta.validation.Valid;
import jakarta.validation.constraints.*;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;

@Service
class OrderService {
    void place(@NotBlank String customer, @Positive int quantity) {}
}

@Component
class Importer {
    public void load(@Valid @NotNull Batch batch) {}
}

record Batch(String name) {}

@Service
class Ordered {
    void label(@NotNull @Size(max = 3) String code) {}
}
