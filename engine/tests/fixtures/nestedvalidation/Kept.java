import com.fasterxml.jackson.annotation.JsonIgnore;
import jakarta.validation.Valid;
import jakarta.validation.constraints.*;
import java.util.List;

class Kept {
    void create(@Valid Cart cart) {}

    void unchecked(Unused unused) {}
}

class Cart {
    private @Valid Item item;
    private List<@Valid Item> items;
    private Item viaGetter;
    private Plain plain;
    private Account account;

    @JsonIgnore
    private Item hidden;

    @Valid
    Item getViaGetter() {
        return viaGetter;
    }
}

record Item(@NotBlank String code) {}

record Plain(String code) {}

@Entity
class Account {
    @NotBlank
    String owner;
}

record Unused(Item item) {}
