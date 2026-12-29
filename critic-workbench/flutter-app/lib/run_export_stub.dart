import 'run_export_types.dart';
import 'run_models.dart';

// Non-web fallback for downloadRunExport: the browser download
// only exists on the web, so on any other target the call is a
// plain unsupported error, matching how the app refresher treats
// its web-only half. This file imports run_models.dart only, on
// purpose: importing runs_api.dart here would make the VM test
// compiler load the client's web-only chain (api_client,
// token_store) through the conditional export.
Future<void> downloadRunExport(
  RunsExportClient client,
  RunRecord run,
  String format,
) {
  throw UnsupportedError('Run export downloads are available on the web.');
}

// The slice of the runs client the export download needs. The web
// implementation receives the real client, whose exportRun method
// satisfies this shape without either file importing the other.
