package events;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Meter {
    @Id
    public Long id;

    public int paid;
    public int logins;
    public int mails;
}
