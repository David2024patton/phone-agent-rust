import 'dart:html' as html;
import 'dart:typed_data';

// file_picker is not in pubspec.yaml, so file selection goes through the
// browser's own file input. The app ships as Flutter Web only, which is
// what makes dart:html safe here (the token store uses the same seam).
// Files are read into memory in the browser and handed to the upload API;
// nothing is staged anywhere until the server accepts the upload.
class PickedUploadFile {
  const PickedUploadFile({
    required this.name,
    required this.sizeBytes,
    required this.type,
    required this.bytes,
  });

  final String name;
  final int sizeBytes;
  final String type;
  final List<int> bytes;
}

Future<List<PickedUploadFile>> pickUploadFiles() async {
  final html.FileUploadInputElement input = html.FileUploadInputElement()
    ..multiple = true;
  input.click();
  // If the user cancels the dialog the change event never fires and this
  // future simply never completes. The caller changes no state before the
  // await, so a cancel leaves the screen exactly as it was.
  await input.onChange.first;
  final List<html.File> files = input.files ?? const <html.File>[];
  final List<PickedUploadFile> picked = <PickedUploadFile>[];
  for (final html.File file in files) {
    picked.add(
      PickedUploadFile(
        name: file.name,
        sizeBytes: file.size,
        type: file.type,
        bytes: await _readFileBytes(file),
      ),
    );
  }
  return picked;
}

Future<List<int>> _readFileBytes(html.File file) async {
  final html.FileReader reader = html.FileReader();
  final Future<html.ProgressEvent> finished = reader.onLoadEnd.first;
  reader.readAsArrayBuffer(file);
  await finished;
  if (reader.error != null) {
    throw StateError('A selected file could not be read.');
  }
  final Object? result = reader.result;
  // Current dart:html hands the result back as a Uint8List; older
  // versions returned the raw ByteBuffer. Accept both. The
  // ByteBuffer-only check shipped first and rejected every real
  // file the picker read: the unit 5 proof walk caught it failing
  // in the app, and a standalone dart2js repro of this exact code
  // printed "result type=Uint8List isByteBuffer=false" before
  // throwing (2026-11-04). The same seam feeds the Dashboard
  // photo picker, so Change photo was broken by it too.
  if (result is Uint8List) {
    return result;
  }
  if (result is ByteBuffer) {
    return result.asUint8List();
  }
  throw StateError('A selected file could not be read.');
}
