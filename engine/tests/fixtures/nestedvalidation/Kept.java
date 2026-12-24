import com.fasterxml.jackson.annotation.JsonIgnore;
import jakarta.validation.Valid;
import jakarta.validation.constraints.*;
import java.util.List;
import org.springframework.validation.annotation.Validated;

@RestController
class Kept {
    void create(@Valid Cart cart) {}

    void unchecked(Unused unused) {}

    void look(@Valid Shipment order) {}

    void look(@Valid Parcel parcel, @Valid Command command) {}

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

interface Tracked extends HasTag {}

interface HasTag {
    @Valid
    Tag getTag();
}

class Parcel extends ParcelBase implements java.io.Serializable, Tracked {
    private Tag tag;
    private transient Tag cached;
    private Tag set;

    @Getter(onMethod_ = @Valid)
    private Tag generated;

    @JsonIgnore
    void setSet(Tag tag) {}

    @Override
    @Valid
    Tag getInherited() {
        return super.getInherited();
    }
}

class ParcelBase {
    private Tag inherited;
}

record Tag(@NotBlank(message = "groups") @NotNull(groups = Create.class) String text) {}

class Command implements Comparable<Compared> {}

class Compared {
    private Choice other;
}

class PlainService {
    void save(@Valid Unused unused) {}
}
