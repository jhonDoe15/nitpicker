package alone;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Meter {
    @Id
    public Long id;

    public int shared;
    public int classListener;
    public int twice;
    public int own;
    public int quartz;
    public int timer;
    public int xxl;
    public int worker;
    public int behindALock;
}
