package shop;

import javax.annotation.Nullable;
import lombok.AllArgsConstructor;
import lombok.NoArgsConstructor;
import lombok.Setter;
import lombok.Value;

@NoArgsConstructor
@AllArgsConstructor
@Setter
public class Account {
    private String owner;
    @Nullable private String alias;

    public int ownerLength() {
        return owner.length();
    }

    @Value
    public static class Snapshot {
        String owner;
        @Nullable String alias;

        public int aliasLength() {
            return alias.length();
        }
    }

    public static Snapshot snapshot(@Nullable String owner) {
        return new Snapshot(owner, null);
    }
}
