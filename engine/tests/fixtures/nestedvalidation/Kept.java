import com.fasterxml.jackson.annotation.JsonIgnore;
import jakarta.validation.Valid;
import jakarta.validation.constraints.*;
import java.util.List;
import org.springframework.validation.annotation.Validated;

class Kept {
    void create(@Valid Cart cart) {}

    void unchecked(Unused unused) {}

    void look(@Valid Shipment order) {}

    void update(@Validated(Update.class) Grouped grouped) {}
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

interface HasAddress {
    @Valid
    Note getNote();
}

class Shipment implements HasAddress {
    private Note note;
    private @Valid List<Choice> choices;
    private Choice chosen;
    private Constants constants;
    private Describing describing;

    public Note getNote() {
        return note;
    }
}

record Note(@NotBlank String text) {}

class Constants {
    static final @NotBlank String KEY = "key";
}

class Describing {
    @NotNull
    String describe() {
        return "";
    }
}

record Grouped(@NotNull(groups = Update.class) Scoped scoped) {}

record Scoped(@NotBlank(groups = Create.class) String text) {}

record Choice(@NotBlank String text) {}
