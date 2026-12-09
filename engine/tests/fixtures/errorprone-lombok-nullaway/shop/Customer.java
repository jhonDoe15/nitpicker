package shop;

import javax.annotation.Nullable;
import lombok.Data;

@Data
public class Customer {
    private String name;
    @Nullable private String nickname;
    private final String id;

    public int nicknameLength() {
        return getNickname().length();
    }

    public int nameLength() {
        return getName().length();
    }

    public void clear() {
        setNickname(null);
        setName(null);
    }
}
