export const EVIDENCE_CALLS = [
  {
    names: ['executeQuery', 'executeUpdate', 'executeBatch', 'executeLargeUpdate'],
    imports: [
      'java.sql.',
      'javax.sql.',
      'org.springframework.jdbc.',
      'jakarta.persistence.',
      'javax.persistence.',
    ],
  },
  {
    names: ['block', 'blockFirst', 'blockLast', 'blockOptional'],
    imports: ['reactor.core.', 'org.springframework.web.reactive.'],
  },
];
