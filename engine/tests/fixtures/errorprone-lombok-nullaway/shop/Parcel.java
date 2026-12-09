package shop;

import javax.annotation.Nullable;
import lombok.Builder;
import lombok.Getter;

@Builder
@Getter
public class Parcel {
    private final String label;
    @Nullable private final String note;

    public static Parcel blank() {
        return Parcel.builder().label(null).note(null).build();
    }

    public int noteLength() {
        return note.length() + getNote().length();
    }
}
