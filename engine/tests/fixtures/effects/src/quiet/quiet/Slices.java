package quiet;

import com.google.common.collect.Lists;
import jakarta.persistence.EntityManager;
import jakarta.persistence.Query;
import java.util.Deque;
import java.util.List;

/**
 * A query given a slice by a statement of its own runs once per slice when the loop steps through slices: a stride
 * it moves itself, or the parts of a partition. A loop driven by anything else, a stride of one, a stride loop in a
 * body run per item, and a copy of a list the body captured still run it per item.
 */
public class Slices {
    private final EntityManager em;

    public Slices(EntityManager em) {
        this.em = em;
    }

    public void eachPart(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 400)) {
            Query query = em.createNativeQuery("select * from note where id in (:sought)");
            query.setParameter("sought", part);
            query.getResultList();
        }
    }

    public void eachSpan(List<Long> ids, int span) {
        for (int from = 0; from < ids.size(); from = from + span) {
            Query query = em.createNativeQuery("select * from note where id in (:sought)");
            query.setParameter("sought", ids.subList(from, Math.min(from + span, ids.size())));
            query.getResultList();
        }
    }

    public void eachIdOfPart(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 400)) {
            for (Long id : part) {
                Query query = em.createNativeQuery("select * from note where id = :pick");
                query.setParameter("pick", id);
                query.getResultList();
            }
        }
    }

    public void drainSliced(Deque<Long> owners, List<Long> ids) {
        while (!owners.isEmpty()) {
            Long owner = owners.poll();
            Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
            query.setParameter("steward", owner);
            query.setParameter("sought", ids.subList(0, Math.min(400, ids.size())));
            query.getResultList();
        }
    }

    public void eachSingle(List<Long> ids) {
        for (int at = 0; at < ids.size(); at++) {
            Query query = em.createNativeQuery("select * from note where id in (:sought)");
            query.setParameter("sought", ids.subList(at, at + 1));
            query.getResultList();
        }
    }

    public void eachOwnerStrided(List<Long> owners, List<Long> ids) {
        owners.forEach(owner -> {
            for (int from = 0; from < ids.size(); from += 400) {
                Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
                query.setParameter("steward", owner);
                query.setParameter("sought", ids.subList(from, Math.min(from + 400, ids.size())));
                query.getResultList();
            }
        });
    }

    public void eachOwnerCopy(List<Long> owners, List<Long> ids) {
        for (Long owner : owners) {
            clocked(() -> em.createNativeQuery("select * from note where owner = :steward and id in (:sought)")
                    .setParameter("steward", owner)
                    .setParameter("sought", List.copyOf(ids))
                    .getResultList());
        }
    }

    private static void clocked(Runnable body) {
        body.run();
    }
}
