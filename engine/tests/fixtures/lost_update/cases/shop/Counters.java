package shop;

import java.math.BigDecimal;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

@Service
public class Counters {
    private final Members members;
    private final Tasks tasks;

    public Counters(Members members, Tasks tasks) {
        this.members = members;
        this.tasks = tasks;
    }

    @Transactional
    public void views(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setViewCount(member.getViewCount() + 1); // reported
    }

    @Transactional
    public void items(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setQuantity(member.getQuantity() + 1); // reported
    }

    @Transactional
    public void signIns(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setLoginAttempts(member.getLoginAttempts() + 1); // reported
    }

    @Transactional
    public void codes(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setOtpAttempts(member.getOtpAttempts() + 1); // reported
    }

    @Transactional
    public void again(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setRetryCount(member.getRetryCount() + 1);
    }

    @Transactional
    public void order(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setSortOrder(member.getSortOrder() + 1);
    }

    @Transactional
    public void urgency(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setPriority(member.getPriority() + 1);
    }

    @Transactional
    public void nesting(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setDepth(member.getDepth() + 1);
    }

    @Transactional
    public void days(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setStreak(member.getStreak() + 1);
    }

    @Transactional
    public void edition(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setRevision(member.getRevision() + 1);
    }

    @Transactional
    public void neverUpdated(Long id) {
        Member member = members.findById(id).orElseThrow();
        member.setJoined(member.getJoined() + 1);
    }

    @Transactional
    public void twoAtOnce(Long id, int count) {
        members.findById(id).orElseThrow().buy(count); // reported
    }

    @Transactional
    public void interest(Long id, BigDecimal rate) {
        Member member = members.findById(id).orElseThrow();
        member.setTotal(member.getTotal().add(member.getTotal().multiply(rate)));
    }

    @Transactional
    public void sumOfTheRequest(Long id, int[] amounts) {
        Member member = members.findById(id).orElseThrow();
        member.setPoints(0);
        for (int amount : amounts) {
            member.setPoints(member.getPoints() + amount);
        }
    }

    @Transactional
    public void addedToTheStoredSum(Long id, int[] amounts) {
        Member member = members.findById(id).orElseThrow();
        for (int amount : amounts) {
            member.setPoints(member.getPoints() + amount); // reported
        }
    }

    public void justCreated(Long id, int amount) {
        Member member = new Member();
        member.setId(id + 1);
        member = members.save(member);
        member.setPoints(member.getPoints() + amount);
        members.save(member);
    }

    public void foundOrCreated(Long id, int amount) {
        Member member = members.findById(id).orElseGet(Member::new);
        member.setId(id);
        member.setPoints(member.getPoints() + amount); // reported
        members.save(member);
    }

    @Transactional
    public void run(Long id) {
        Task task = tasks.findById(id).orElseThrow();
        task.setAttempts(task.getAttempts() + 1);
    }
}
