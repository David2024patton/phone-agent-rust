import 'dart:html' as html;

import 'run_export_types.dart';
import 'run_models.dart';

// Downloads an exported report through an authenticated fetch,
// then hands the bytes to the browser as a file download. A plain
// link cannot be used because the export endpoint requires the
// Bearer header.
Future<void> downloadRunExport(
  RunsExportClient client,
  RunRecord run,
  String format,
) async {
  final List<int> bytes = await client.exportRun(run.id, format);
  final String mime = switch (format) {
    'pdf' => 'application/pdf',
    'md' => 'text/markdown',
    _ => 'text/plain',
  };
  final html.Blob blob = html.Blob(<List<int>>[bytes], mime);
  final String url = html.Url.createObjectUrlFromBlob(blob);
  final String shortId = run.id.length <= 8 ? run.id : run.id.substring(0, 8);
  final html.AnchorElement anchor = html.AnchorElement(href: url)
    ..setAttribute('download', 'run-$shortId.$format')
    ..style.display = 'none';
  html.document.body?.children.add(anchor);
  anchor.click();
  anchor.remove();
  html.Url.revokeObjectUrl(url);
}
