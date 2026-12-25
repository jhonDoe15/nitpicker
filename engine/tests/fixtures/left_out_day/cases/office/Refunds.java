package office;

import com.baomidou.mybatisplus.core.conditions.query.LambdaQueryWrapper;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;
import org.springframework.jdbc.core.JdbcTemplate;

/** The same with MyBatis, MyBatis-Plus and plain SQL. */
public class Refunds {
    private static final String INSIDE = "select count(*) from refund where sent_at between ? and ?";
    private static final String BEFORE = "select count(*) from refund where sent_at >= ? and sent_at < ?";
    private final RefundMapper mapper;
    private final JdbcTemplate jdbc;

    public Refunds(RefundMapper mapper, JdbcTemplate jdbc) {
        this.mapper = mapper;
        this.jdbc = jdbc;
    }

    public void send(Refund refund) {
        refund.setSentAt(LocalDateTime.now());
        mapper.insert(refund);
    }

    public List<Refund> statement(LocalDate from, LocalDate to) {
        return mapper.inside(from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Refund> wrapperBetween(LocalDate from, LocalDate to) {
        var inside = new LambdaQueryWrapper<Refund>();
        inside.between(Refund::getSentAt, from.atStartOfDay(), to.atStartOfDay()); // reported
        return mapper.selectList(inside);
    }

    public List<Refund> wrapperPair(LocalDate from, LocalDate to) {
        var inside = new LambdaQueryWrapper<Refund>();
        inside.ge(Refund::getSentAt, from.atStartOfDay()).le(Refund::getSentAt, to.atStartOfDay()); // reported
        return mapper.selectList(inside);
    }

    public Long plainSql(LocalDate from, LocalDate to) {
        return jdbc.queryForObject(INSIDE, Long.class, from.atStartOfDay(), to.atStartOfDay()); // reported
    }

    public List<Refund> statementWithAnOpenEnd(LocalDate from, LocalDate to) {
        return mapper.before(from.atStartOfDay(), to.atStartOfDay());
    }

    public List<Refund> wrapperWithTheNextDay(LocalDate from, LocalDate to) {
        var inside = new LambdaQueryWrapper<Refund>();
        inside.ge(Refund::getSentAt, from.atStartOfDay()).lt(Refund::getSentAt, to.plusDays(1).atStartOfDay());
        return mapper.selectList(inside);
    }

    public Long plainSqlWithAnOpenEnd(LocalDate from, LocalDate to) {
        return jdbc.queryForObject(BEFORE, Long.class, from.atStartOfDay(), to.atStartOfDay());
    }
}
