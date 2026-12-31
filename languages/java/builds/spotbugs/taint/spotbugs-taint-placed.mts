import type { Placed } from '../typed/placement.mts';

const WARNING = 'warning';
const INJECTION_LEVELS = { 1: WARNING, 2: WARNING };
const LOG_LEVELS = { 2: WARNING, 3: 'note' };

export const INJECTIONS: readonly string[] = [
  'PATH_TRAVERSAL_IN',
  'PATH_TRAVERSAL_OUT',
  'SQL_INJECTION_JDBC',
  'SQL_INJECTION_SPRING_JDBC',
  'SQL_INJECTION_JPA',
  'COMMAND_INJECTION',
  'LDAP_INJECTION',
  'SCALA_PATH_TRAVERSAL_IN',
  'SCALA_COMMAND_INJECTION',
  'UNVALIDATED_REDIRECT',
  'URLCONNECTION_SSRF_FD',
  'XSS_SERVLET',
  'HTTP_RESPONSE_SPLITTING',
  'SQL_INJECTION',
  'SQL_INJECTION_HIBERNATE',
  'SQL_INJECTION_JDO',
  'SQL_INJECTION_TURBINE',
  'SQL_INJECTION_VERTX',
  'SCALA_SQL_INJECTION_SLICK',
  'SCALA_SQL_INJECTION_ANORM',
  'CRLF_INJECTION_LOGS',
  'XPATH_INJECTION',
  'SPEL_INJECTION',
  'EL_INJECTION',
  'SCRIPT_ENGINE_INJECTION',
  'EXTERNAL_CONFIG_CONTROL',
  'SMTP_HEADER_INJECTION',
  'HTTP_PARAMETER_POLLUTION',
  'BEAN_PROPERTY_INJECTION',
  'SPRING_FILE_DISCLOSURE',
  'STRUTS_FILE_DISCLOSURE',
  'FORMAT_STRING_MANIPULATION',
  'TRUST_BOUNDARY_VIOLATION',
  'POTENTIAL_XML_INJECTION',
  'PERMISSIVE_CORS',
];

export const TAINT_PLACED: Readonly<Record<string, Placed>> = {
  PATH_TRAVERSAL_IN: { text: 'Potential Path Traversal (file read)', levels: INJECTION_LEVELS },
  PATH_TRAVERSAL_OUT: { text: 'Potential Path Traversal (file write)', levels: INJECTION_LEVELS },
  SQL_INJECTION_JDBC: { text: 'Potential JDBC Injection', levels: INJECTION_LEVELS },
  SQL_INJECTION_SPRING_JDBC: {
    text: 'Potential JDBC Injection (Spring JDBC)',
    levels: INJECTION_LEVELS,
  },
  SQL_INJECTION_JPA: { text: 'Potential SQL/JPQL Injection (JPA)', levels: INJECTION_LEVELS },
  COMMAND_INJECTION: { text: 'Potential Command Injection', levels: INJECTION_LEVELS },
  LDAP_INJECTION: { text: 'Potential LDAP Injection', levels: INJECTION_LEVELS },
  SCALA_PATH_TRAVERSAL_IN: {
    text: 'Potential Path Traversal using Scala API (file read)',
    levels: INJECTION_LEVELS,
  },
  SCALA_COMMAND_INJECTION: {
    text: 'Potential Command Injection (Scala)',
    levels: INJECTION_LEVELS,
  },
  UNVALIDATED_REDIRECT: { text: 'Unvalidated Redirect', levels: INJECTION_LEVELS },
  URLCONNECTION_SSRF_FD: {
    text: 'URLConnection Server-Side Request Forgery (SSRF) and File Disclosure',
    levels: INJECTION_LEVELS,
  },
  XSS_SERVLET: { text: 'Potential XSS in Servlet', levels: INJECTION_LEVELS },
  HTTP_RESPONSE_SPLITTING: { text: 'Potential HTTP Response Splitting', levels: INJECTION_LEVELS },
  SQL_INJECTION: { text: 'Potential SQL Injection', levels: INJECTION_LEVELS },
  SQL_INJECTION_HIBERNATE: {
    text: 'Potential SQL/HQL Injection (Hibernate)',
    levels: INJECTION_LEVELS,
  },
  SQL_INJECTION_JDO: { text: 'Potential SQL/JDOQL Injection (JDO)', levels: INJECTION_LEVELS },
  SQL_INJECTION_TURBINE: { text: 'Potential SQL Injection with Turbine', levels: INJECTION_LEVELS },
  SQL_INJECTION_VERTX: {
    text: 'Potential SQL Injection with Vert.x Sql Client',
    levels: INJECTION_LEVELS,
  },
  SCALA_SQL_INJECTION_SLICK: { text: 'Potential Scala Slick Injection', levels: INJECTION_LEVELS },
  SCALA_SQL_INJECTION_ANORM: { text: 'Potential Scala Anorm Injection', levels: INJECTION_LEVELS },
  CRLF_INJECTION_LOGS: { text: 'Potential CRLF Injection for logs', levels: LOG_LEVELS },
  XPATH_INJECTION: { text: 'Potential XPath Injection', levels: INJECTION_LEVELS },
  SPEL_INJECTION: {
    text: 'Potential code injection when using Spring Expression',
    levels: INJECTION_LEVELS,
  },
  EL_INJECTION: {
    text: 'Potential code injection when using Expression Language (EL)',
    levels: INJECTION_LEVELS,
  },
  SCRIPT_ENGINE_INJECTION: {
    text: 'Potential code injection when using Script Engine',
    levels: INJECTION_LEVELS,
  },
  EXTERNAL_CONFIG_CONTROL: {
    text: 'Potential external control of configuration',
    levels: INJECTION_LEVELS,
  },
  SMTP_HEADER_INJECTION: { text: 'SMTP Header Injection', levels: INJECTION_LEVELS },
  HTTP_PARAMETER_POLLUTION: { text: 'HTTP Parameter Pollution', levels: INJECTION_LEVELS },
  BEAN_PROPERTY_INJECTION: { text: 'JavaBeans Property Injection', levels: INJECTION_LEVELS },
  SPRING_FILE_DISCLOSURE: { text: 'Spring File Disclosure', levels: INJECTION_LEVELS },
  STRUTS_FILE_DISCLOSURE: { text: 'Struts File Disclosure', levels: INJECTION_LEVELS },
  FORMAT_STRING_MANIPULATION: { text: 'Format String Manipulation', levels: INJECTION_LEVELS },
  TRUST_BOUNDARY_VIOLATION: { text: 'Trust Boundary Violation', levels: INJECTION_LEVELS },
  POTENTIAL_XML_INJECTION: {
    text: 'An unsafe string is potentially injected into an XML string',
    levels: { 2: WARNING },
  },
  PERMISSIVE_CORS: { text: 'Overly permissive CORS policy', levels: INJECTION_LEVELS },
};
