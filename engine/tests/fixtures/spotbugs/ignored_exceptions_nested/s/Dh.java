package s;
import java.io.*;
import java.sql.*;
class Dh { boolean stop; Connection c;
  PreparedStatement d01(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  void d02(Connection c, String q, InputStream i) throws Exception {
try
{
c.prepareStatement(q);
return;
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  void d03(Connection c, String q, InputStream i) throws Exception {
try
{
c.prepareStatement(q);
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  void d04(Connection c, String q, InputStream i) throws Exception {
try
{
c.commit();
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d05(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { this.c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d06(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d07(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d08(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (Exception e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d09(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { i.read(); } catch (IOException x) {}
throw e;
}
}
  PreparedStatement d10(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { i.read(); i.read(); } catch (IOException x) {}
throw e;
}
}
  PreparedStatement d11(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { i.read(); i.read(); } catch (Exception x) {}
throw e;
}
}
  PreparedStatement d12(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw new IOException(e);
}
}
  PreparedStatement d13(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
return null;
}
}
  PreparedStatement d14(Connection c, String q, InputStream i) throws Exception {
try
{
i.read();return null;
}
catch (IOException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d15(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw new IOException(e);
}
}
  void d16(Connection c, String q, InputStream i) throws Exception {
try
{
c.commit();c.commit();c.commit();return;
}
catch (SQLException | RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  void d17(Connection c, String q, InputStream i) throws Exception {
try
{
c.commit();c.commit();c.commit();return;
}
catch (SQLException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  int d18(Connection c, String q, InputStream i) throws Exception {
try
{
return 1;
}
catch (RuntimeException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
  PreparedStatement d19(Connection c, String q, InputStream i) throws Exception {
try
{
PreparedStatement s = c.prepareStatement(q);
return s;
}
catch (SQLException | RuntimeException e)
{
try { i.read(); } catch (Exception x) {}
throw e;
}
}
  PreparedStatement d20(Connection c, String q, InputStream i) throws Exception {
try
{
return null;
}
catch (IllegalStateException e)
{
try { c.close(); } catch (SQLException ignored) {}
throw e;
}
}
}
