package shop;

import jakarta.validation.constraints.NotNull;
import org.springframework.stereotype.Service;

@Service
public class UncheckedService {
    public void place(@NotNull String id) {
    }
}
