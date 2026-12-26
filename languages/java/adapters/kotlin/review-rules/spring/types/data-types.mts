import { group } from '../spring-types.mts';

const ENTITY_ANNOTATION = 'Entity';
const SAVE_AND_FLUSH = 'saveAndFlush';
const DELETE = 'delete';
const DELETE_BY_ID = 'deleteById';
const SAVE_ALL = 'saveAll';
const SAVE_ALL_AND_FLUSH = 'saveAllAndFlush';
const DELETE_ALL = 'deleteAll';
const DELETE_ALL_BY_ID = 'deleteAllById';
const DELETE_ALL_IN_BATCH = 'deleteAllInBatch';
const DATA = 'org.springframework.data';
const HIBERNATE = 'org.hibernate.annotations';

function persistence(...names: string[]): Set<string> {
  return new Set(
    names.flatMap((name) => [`jakarta.persistence.${name}`, `javax.persistence.${name}`]),
  );
}

export const ENTITY = persistence(ENTITY_ANNOTATION);
export const ENTITY_CLASSES = persistence(ENTITY_ANNOTATION, 'MappedSuperclass');
export const COLUMN_HOLDERS = persistence(ENTITY_ANNOTATION, 'MappedSuperclass', 'Embeddable');
export const TO_ONE = persistence('ManyToOne', 'OneToOne');
export const TO_MANY = persistence('OneToMany', 'ManyToMany', 'ElementCollection');
export const MANY_TO_MANY = persistence('ManyToMany');
export const ORDER_COLUMN = persistence('OrderColumn');
export const IDS = persistence('Id', 'EmbeddedId');
export const VERSION = persistence('Version');
export const GENERATED_VALUE = persistence('GeneratedValue');
export const ENUMERATED = persistence('Enumerated');
export const MAP_KEY_ENUMERATED = persistence('MapKeyEnumerated');
export const ELEMENT_COLLECTION = persistence('ElementCollection');
export const QUERY_TYPES = persistence('Query', 'TypedQuery');
export const NAMED_QUERIES = persistence('NamedQuery', 'NamedQueries');
export const NAMED_GRAPHS = persistence('NamedEntityGraph', 'NamedEntityGraphs');
export const CRITERIA_FETCHES = persistence('criteria.Root', 'criteria.Fetch', 'criteria.Join');
export const IMMUTABLE = group([`${HIBERNATE}.Immutable`]);
export const NOT_COLUMNS = group([
  ...persistence('Transient', 'Convert'),
  'kotlin.jvm.Transient',
  `${HIBERNATE}.JdbcTypeCode`,
  `${HIBERNATE}.JdbcType`,
  `${HIBERNATE}.Type`,
]);
export const JDK_ENUMS = group([
  'java.time.DayOfWeek',
  'java.time.Month',
  'java.time.temporal.ChronoUnit',
  'java.util.concurrent.TimeUnit',
  'java.math.RoundingMode',
]);

export const JPA_QUERY = group([`${DATA}.jpa.repository.Query`]);
export const ENTITY_GRAPH = group([`${DATA}.jpa.repository.EntityGraph`]);
export const NATIVE_QUERY = group([`${DATA}.jpa.repository.NativeQuery`]);
export const MODIFYING = group([`${DATA}.jpa.repository.Modifying`]);
export const QUERY_ANNOTATIONS = group([
  `${DATA}.jpa.repository.Query`,
  `${DATA}.jpa.repository.NativeQuery`,
  `${DATA}.jpa.repository.query.Procedure`,
  `${DATA}.jpa.repository.Procedure`,
  `${DATA}.jdbc.repository.query.Query`,
  `${DATA}.r2dbc.repository.Query`,
  `${DATA}.mongodb.repository.Query`,
  `${DATA}.mongodb.repository.Aggregation`,
  `${DATA}.neo4j.repository.query.Query`,
  `${DATA}.cassandra.repository.Query`,
  `${DATA}.couchbase.repository.Query`,
  `${DATA}.elasticsearch.annotations.Query`,
]);
export const SUPPRESS = group(['kotlin.Suppress', 'java.lang.SuppressWarnings']);

export const INHERITED_METHODS = group([
  'findById',
  'findAll',
  'findAllById',
  'findOne',
  'findBy',
  'count',
  'exists',
  'existsById',
  'save',
  SAVE_ALL,
  SAVE_AND_FLUSH,
  SAVE_ALL_AND_FLUSH,
  DELETE,
  DELETE_BY_ID,
  DELETE_ALL,
  DELETE_ALL_BY_ID,
  DELETE_ALL_IN_BATCH,
  'deleteAllByIdInBatch',
  'getReferenceById',
]);
export const ENTITY_WRITES = group([
  'save',
  SAVE_AND_FLUSH,
  DELETE,
  DELETE_BY_ID,
  'persist',
  'merge',
  'remove',
]);
export const STANDARD_WRITES = group([
  'save',
  SAVE_AND_FLUSH,
  SAVE_ALL,
  SAVE_ALL_AND_FLUSH,
  DELETE,
  DELETE_BY_ID,
  DELETE_ALL,
  DELETE_ALL_BY_ID,
  DELETE_ALL_IN_BATCH,
  'deleteAllByIdInBatch',
  'flush',
]);
export const BATCH_WRITES = group([
  SAVE_ALL,
  SAVE_ALL_AND_FLUSH,
  DELETE_ALL,
  DELETE_ALL_BY_ID,
  DELETE_ALL_IN_BATCH,
]);
export const FLUSHES = group([SAVE_AND_FLUSH, SAVE_ALL_AND_FLUSH, 'flush']);
export const LIST_TYPES = group([
  'List',
  'LinkedList',
  'MutableList',
  'ArrayList',
  'Collection',
  'MutableCollection',
  'mutableListOf',
  'arrayListOf',
  'listOf',
  'emptyList',
]);

export const MANY_TO_ONE = persistence('ManyToOne');
export const JOIN_COLUMN = persistence('JoinColumn');
export const JOIN_COLUMNS = persistence('JoinColumns');
export const SHARED_KEYS = persistence('MapsId', 'JoinTable');
export const PRIMARY_KEY = persistence('Id');
export const TABLE = persistence('Table');
