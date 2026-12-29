// The slice of the runs client the report export download needs:
// one call that returns the exported report's bytes. Declared on
// its own so neither export implementation has to import the
// client library (which would pull the web-only session chain
// into VM test compiles through the conditional export).
abstract class RunsExportClient {
  Future<List<int>> exportRun(String id, String format);
}
