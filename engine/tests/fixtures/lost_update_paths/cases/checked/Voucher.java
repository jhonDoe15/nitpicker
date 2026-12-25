package checked;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
class Voucher {
    @Id
    Long id;

    private int uses;

    int getUses() {
        return uses;
    }

    void setUses(int uses) {
        this.uses = uses;
    }
}
