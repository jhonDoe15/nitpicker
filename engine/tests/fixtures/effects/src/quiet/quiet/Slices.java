package quiet;

import com.google.common.collect.Lists;
import jakarta.persistence.EntityManager;
import jakarta.persistence.Query;
import java.util.Arrays;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/**
 * A query given a slice by a statement of its own runs once per slice when the loop steps through slices: a stride
 * it moves itself, or the parts of a partition it walks. A loop driven by anything else, a stride of one, a start
 * set again each pass or worked out from the item, one part taken by a fixed index, a stride loop in a body run per
 * item, a copy of a list the body captured, and a copy of an outer loop's element or of a split string still run it
 * per item.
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

    public void eachOwnerRest(List<Long> owners, List<Long> ids) {
        for (int at = 0; at < owners.size(); at++) {
            int done = String.valueOf(owners.get(at)).length();
            Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
            query.setParameter("steward", owners.get(at));
            query.setParameter("sought", ids.subList(done, ids.size()));
            query.getResultList();
        }
    }

    public void drainStartLocal(Deque<Long> owners, List<Long> ids) {
        while (!owners.isEmpty()) {
            Long owner = owners.poll();
            int start = 0;
            Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
            query.setParameter("steward", owner);
            query.setParameter("sought", ids.subList(start, Math.min(start + 400, ids.size())));
            query.getResultList();
        }
    }

    public void drainFirstPart(Deque<Long> owners, List<Long> ids) {
        List<List<Long>> parts = Lists.partition(ids, 400);
        while (!owners.isEmpty()) {
            Long owner = owners.poll();
            Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
            query.setParameter("steward", owner);
            query.setParameter("sought", parts.get(0));
            query.getResultList();
        }
    }

    public void eachNoteTagged(List<Note> notes, String glyphs) {
        for (Note note : notes) {
            List<String> plucked = Arrays.stream(glyphs.split(",")).map(String::trim).collect(Collectors.toList());
            em.createNativeQuery("select * from note where id = :pick and glyph in (:glyphs)")
                    .setParameter("pick", note.id)
                    .setParameter("glyphs", plucked)
                    .getResultList();
        }
    }

    public void eachGroupNote(List<List<Long>> groups, List<Note> notes) {
        for (List<Long> group : groups) {
            for (Note note : notes) {
                List<Long> loftier = group.stream().filter(id -> id > note.id).collect(Collectors.toList());
                em.createNativeQuery("select * from note where id in (:sought)")
                        .setParameter("sought", loftier)
                        .getResultList();
            }
        }
    }

    public void eachOwnerNote(Map<Long, List<Long>> idsByOwner, List<Note> notes) {
        for (Map.Entry<Long, List<Long>> entry : idsByOwner.entrySet()) {
            for (Note note : notes) {
                List<Long> loftier = entry.getValue().stream().filter(id -> id > note.id).collect(Collectors.toList());
                em.createNativeQuery("select * from note where id in (:sought)")
                        .setParameter("sought", loftier)
                        .getResultList();
            }
        }
    }

    public void eachOwnerNoteLambda(Map<Long, List<Long>> idsByOwner, List<Note> notes) {
        idsByOwner.forEach((owner, ids) -> {
            for (Note note : notes) {
                em.createNativeQuery("select * from note where id in (:sought)")
                        .setParameter("sought", ids.stream().filter(id -> id > note.id).collect(Collectors.toList()))
                        .getResultList();
            }
        });
    }

    private static void clocked(Runnable body) {
        body.run();
    }
}
