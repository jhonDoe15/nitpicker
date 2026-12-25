package p;

import jakarta.persistence.EntityManager;
import java.util.List;

record Range(int from, int to) {
}

class SliceStarts {
    private static final String REST = "select r from Row r where r.owner = :owner and r.id in (:ids)";
    private static final String PART = "select r from Row r where r.id in (:ids)";
    private EntityManager entityManager;

    void counted(List<String> ids) {
        for (int start = 0; start < ids.size(); start += 500) {
            entityManager.createQuery(PART)
                .setParameter("ids", ids.subList(start, Math.min(start + 500, ids.size()))).getResultList();
        }
    }

    void startOfAPage(List<String> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            entityManager.createQuery(PART)
                .setParameter("ids", ids.subList(startOf(page), startOf(page + 1))).getResultList();
        }
    }

    void startsFromATable(List<String> ids, List<Integer> starts, int[] ends) {
        for (int at = 0; at < starts.size(); at++) {
            entityManager.createQuery(PART)
                .setParameter("ids", ids.subList(starts.get(at), Math.min(ends[at], ids.size()))).getResultList();
        }
    }

    void rangeOfTheItem(List<String> ids, List<Range> ranges) {
        for (int at = 0; at < ranges.size(); at++) {
            entityManager.createQuery(PART)
                .setParameter("ids", ids.subList(ranges.get(at).from(), ranges.get(at).to())).getResultList();
        }
    }

    void rangeOfAnArray(List<String> ids, Range[] ranges) {
        for (int at = 0; at < ranges.length; at++) {
            entityManager.createQuery(PART)
                .setParameter("ids", ids.subList(ranges[at].from(), ranges[at].to())).getResultList();
        }
    }

    void convertedStart(List<String> ids, List<Long> starts) {
        for (int at = 0; at < starts.size(); at++) {
            entityManager.createQuery(PART)
                .setParameter("ids", ids.subList(Math.toIntExact(starts.get(at)), ids.size())).getResultList();
        }
    }

    void partOfTheList(List<List<String>> lists) {
        for (int at = 0; at < lists.size(); at++) {
            entityManager.createQuery(PART)
                .setParameter("ids", lists.get(at).subList(0, 500)).getResultList();
        }
    }

    void restAfterTheOwner(List<String> owners, List<String> ids) {
        for (int at = 0; at < owners.size(); at++) {
            entityManager.createQuery(REST).setParameter("owner", owners.get(at)) // loud
                .setParameter("ids", ids.subList(owners.get(at).length(), ids.size())).getResultList();
        }
    }

    void restAfterWhatIsDone(List<String> owners, List<String> ids) {
        for (int at = 0; at < owners.size(); at++) {
            entityManager.createQuery(REST).setParameter("owner", owners.get(at)) // loud
                .setParameter("ids", ids.subList(doneBy(owners.get(at)), ids.size())).getResultList();
        }
    }

    void restAfterAnArray(String[][] owners, List<String> ids) {
        for (int at = 0; at < owners.length; at++) {
            entityManager.createQuery(REST).setParameter("owner", owners[at][0]) // loud
                .setParameter("ids", ids.subList(owners[at].length, ids.size())).getResultList();
        }
    }

    void restInALocal(List<String> owners, List<String> ids) {
        for (int at = 0; at < owners.size(); at++) {
            int done = doneBy(owners.get(at));
            entityManager.createQuery(REST).setParameter("owner", owners.get(at)) // loud
                .setParameter("ids", ids.subList(done, ids.size())).getResultList();
        }
    }

    private int startOf(int page) {
        return page * 500;
    }

    private int doneBy(String owner) {
        return owner.length();
    }
}
