package cases.mybatis;

import java.util.List;

public final class ItemExample {
    private boolean distinct;
    private int asked = Integer.MAX_VALUE;

    public final class Criteria {
        public Criteria andNameLike(String name) {
            return this;
        }

        public Criteria andIdIn(List<Integer> ids) {
            asked = ids.size();
            return this;
        }
    }

    public Criteria createCriteria() {
        return new Criteria();
    }

    public void setDistinct(boolean wanted) {
        distinct = wanted;
    }

    public void setOrderByClause(String clause) {
    }

    public int found(int rows) {
        return Math.min(rows, distinct ? 3 : asked);
    }
}
