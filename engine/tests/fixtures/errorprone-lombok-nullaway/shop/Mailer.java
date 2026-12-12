package shop;

import javax.annotation.Nullable;
import lombok.NonNull;
import lombok.RequiredArgsConstructor;

@RequiredArgsConstructor
public class Mailer {
    private final Customer customer;
    @Nullable private final Parcel parcel;
    private String subject;

    public int send(@NonNull String body, @Nullable String footer) {
        return body.length() + footer.length() + subject.length() + parcel.noteLength();
    }

    public static Mailer of(@Nullable Customer customer) {
        return new Mailer(customer, null);
    }

    public int checked(@NonNull String text) {
        if (text == null) {
            return 0;
        }
        return text.length();
    }
}
