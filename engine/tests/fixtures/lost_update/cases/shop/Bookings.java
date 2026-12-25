package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Bookings {
    private final Members members;
    private final Desk desk;

    public Bookings(Members members, Desk desk) {
        this.members = members;
        this.desk = desk;
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void strictCaller(Long id, int amount) {
        desk.sharedByTwoCallers(id, amount);
    }

    @Transactional
    public void plainCaller(Long id, int amount) {
        desk.sharedByTwoCallers(id, amount);
    }

    @Transactional
    public void ownStrictTransaction(Long id, int amount) {
        desk.strictInItsOwnTransaction(id, amount);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void strictAroundAnOwnTransaction(Long id, int amount) {
        desk.plainInItsOwnTransaction(id, amount);
    }

    @Transactional(isolation = Isolation.SERIALIZABLE)
    public void strictAroundASuspendedOne(Long id, int amount) {
        desk.withoutTheTransaction(id, amount);
    }

    @Exclusive
    public void composedAnnotation(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
    }

    @Transactional("otherTransactions")
    public void managerOfAnotherDatabase(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
    }
}
