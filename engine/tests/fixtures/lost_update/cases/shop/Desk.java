package shop;

import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Desk {
    private final Members members;

    public Desk(Members members) {
        this.members = members;
    }

    @Transactional
    public void sharedByTwoCallers(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount); // reported
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW, isolation = Isolation.SERIALIZABLE)
    public void strictInItsOwnTransaction(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void plainInItsOwnTransaction(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount); // reported
    }

    @Transactional(propagation = Propagation.NOT_SUPPORTED)
    public void withoutTheTransaction(Long id, int amount) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount); // reported
        members.save(member);
    }

    @Transactional
    public void checkedBeforeTheLock(Long id, int amount) {
        if (members.pointsOf(id) < amount) {
            throw new IllegalStateException("Not enough points");
        }
        Member member = members.findHeld(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
    }

    @Transactional
    public void foundAgainAfterTheLock(Long id, int amount) {
        members.findHeld(id).orElseThrow();
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount);
    }

    @Transactional
    public void ownerIsLocked(Long id, int amount) {
        Member owner = members.findHeld(id).orElseThrow();
        Member member = members.findByTeam(owner.getId()).orElseThrow();
        member.setPoints(member.getPoints() - amount);
    }

    @Transactional
    public void anotherRowIsLocked(Long id, Long parent, int amount) {
        members.findHeld(parent + amount);
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() - amount); // reported
    }

    @Transactional
    public void claimedOnce(Long id, int amount) {
        if (members.claim(id) == 0) {
            return;
        }
        Member member = members.findById(id).orElseThrow();
        member.setPoints(member.getPoints() + amount);
    }
}
