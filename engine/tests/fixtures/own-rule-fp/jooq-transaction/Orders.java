package p;

import org.jooq.DSLContext;
import org.jooq.impl.DSL;
import org.springframework.stereotype.Service;

@Service
class Orders {
  private DSLContext dsl;

  public void throughConfiguration() {
    dsl.transactionResult(cfg -> {
      DSL.using(cfg).insertInto(ORDERS).set(A, 1).execute();
      DSL.using(cfg).update(STOCK).set(B, 2).execute();
      return 1;
    });
  }

  public void throughDslAndLocal() {
    dsl.transaction(trx -> {
      DSLContext tx = DSL.using(trx);
      tx.insertInto(ORDERS).set(A, 1).execute();
      trx.dsl().update(STOCK).set(B, 2).execute();
    });
  }

  public void outerContextInside() {
    dsl.transaction(cfg -> {
      dsl.insertInto(ORDERS).set(A, 1).execute();
      dsl.update(STOCK).set(B, 2).execute();
    });
  }

  public void outerContextWithInnerSubquery() {
    dsl.transaction(cfg -> {
      dsl.insertInto(ORDERS).select(DSL.using(cfg).selectFrom(STOCK)).execute();
      dsl.update(STOCK).set(B, DSL.using(cfg).fetchCount(ORDERS)).execute();
    });
  }

  public void noTransaction() {
    dsl.insertInto(ORDERS).set(A, 1).execute();
    dsl.update(STOCK).set(B, 2).execute();
  }
}
