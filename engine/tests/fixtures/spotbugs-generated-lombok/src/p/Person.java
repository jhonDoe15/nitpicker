package p;

import java.util.Date;
import lombok.Getter;
import lombok.Setter;

@Getter
@Setter
public class Person {
    private String name;
    private Date born;

    public Date bornCopy() {
        return born;
    }

    public void touch() {
        PersonMapperImpl.maybe();
    }
}
