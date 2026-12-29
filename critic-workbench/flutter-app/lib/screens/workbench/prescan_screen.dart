import 'dart:convert';

import 'package:flutter/material.dart';

import '../../prescan_api.dart';
import '../../theme/app_theme.dart';
import '../../upload_picker.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/section_heading.dart';

// The Pre-scan tab (TODO T-I.15). The rule engine runs
// entirely in the browser here, over the same
// critic_engine.wasm the server hosts, so a user can see the
// deterministic catches on material before submitting it
// anywhere. Nothing on this screen is sent to the server:
// the picked files and pasted text stay in the page, and the
// findings are computed locally by the wasm host in
// web/engine_host.js. Until the user pastes a downloaded
// rules bundle, the scan uses the engine module's own seed
// pack, read from its seed_rules export.
class PrescanScreen extends StatefulWidget {
  const PrescanScreen({super.key, this.client});

  // Injected by tests; the shell uses the default client,
  // which is the web client in the browser build and the
  // stub elsewhere.
  final PrescanClient? client;

  @override
  State<PrescanScreen> createState() => _PrescanScreenState();
}

class _PrescanScreenState extends State<PrescanScreen> {
  late final PrescanClient _client = widget.client ?? const PrescanClient();

  final List<PrescanFile> _files = <PrescanFile>[];
  final TextEditingController _pasteName =
      TextEditingController(text: 'pasted.html');
  final TextEditingController _pasteContent = TextEditingController();
  final TextEditingController _bundleText = TextEditingController();

  bool _scanning = false;
  PrescanResult? _result;
  String _ruleSource = '';

  @override
  void dispose() {
    _pasteName.dispose();
    _pasteContent.dispose();
    _bundleText.dispose();
    super.dispose();
  }

  Future<void> _pickFiles() async {
    final List<PickedUploadFile> picked = await pickUploadFiles();
    if (!mounted) {
      return;
    }
    setState(() {
      for (final PickedUploadFile f in picked) {
        _files.add(
          PrescanFile(
            path: f.name,
            content: utf8.decode(f.bytes, allowMalformed: true),
          ),
        );
      }
    });
  }

  void _addPasted() {
    final String content = _pasteContent.text;
    if (content.trim().isEmpty) {
      showErrorPopup(context, 'Paste some content first, then add it.');
      return;
    }
    final String name = _pasteName.text.trim().isEmpty
        ? 'pasted.txt'
        : _pasteName.text.trim();
    setState(() {
      _files.add(PrescanFile(path: name, content: content));
      _pasteContent.clear();
    });
  }

  Future<void> _scan() async {
    if (_files.isEmpty) {
      showErrorPopup(context, 'Add at least one file to scan.');
      return;
    }
    setState(() {
      _scanning = true;
      _result = null;
    });
    try {
      final List<dynamic> rules;
      final String source;
      if (_bundleText.text.trim().isNotEmpty) {
        rules = rulesFromBundleJson(_bundleText.text.trim());
        source = 'the pasted rules bundle (${rules.length} rules)';
      } else {
        rules = await _client.seedRules();
        source = 'the engine seed pack (${rules.length} rules)';
      }
      final String requestJson =
          buildPrescanRequestJson(files: _files, rules: rules);
      final PrescanResult result = await _client.evaluate(requestJson);
      if (!mounted) {
        return;
      }
      setState(() {
        _result = result;
        _ruleSource = source;
      });
    } on FormatException catch (e) {
      if (mounted) {
        showErrorPopup(context, e.message);
      }
    } catch (e) {
      if (mounted) {
        showErrorPopup(context, 'The pre-scan could not run: $e');
      }
    } finally {
      if (mounted) {
        setState(() => _scanning = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          const SectionHeading(
            eyebrow: 'Rule engine',
            title: 'Browser pre-scan',
            body:
                'The deterministic rule engine runs in this page, over the '
                'same engine binary the server hosts. Add files or paste '
                'text, and the catches appear here before anything is '
                'submitted. Nothing you add leaves the browser.',
          ),
          const SizedBox(height: 16),
          AppCard(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    ElevatedButton.icon(
                      onPressed: _scanning ? null : _pickFiles,
                      icon: const Icon(Icons.attach_file),
                      label: const Text('Pick files'),
                    ),
                    const SizedBox(width: 12),
                    ElevatedButton.icon(
                      onPressed: _scanning ? null : _scan,
                      icon: const Icon(Icons.radar_outlined),
                      label: Text(_scanning ? 'Scanning' : 'Run pre-scan'),
                    ),
                  ],
                ),
                if (_files.isNotEmpty) ...<Widget>[
                  const SizedBox(height: 16),
                  for (int i = 0; i < _files.length; i++)
                    ListTile(
                      dense: true,
                      leading: const Icon(Icons.description_outlined),
                      title: Text(_files[i].path),
                      subtitle: Text('${_files[i].sizeBytes} bytes'),
                      trailing: IconButton(
                        icon: const Icon(Icons.close),
                        onPressed: () =>
                            setState(() => _files.removeAt(i)),
                      ),
                    ),
                ],
                const SizedBox(height: 16),
                TextField(
                  controller: _pasteName,
                  decoration: const InputDecoration(
                    labelText: 'Pasted file name',
                    hintText: 'page.html',
                  ),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: _pasteContent,
                  minLines: 4,
                  maxLines: 10,
                  decoration: const InputDecoration(
                    labelText: 'Paste content to scan',
                    alignLabelWithHint: true,
                  ),
                ),
                const SizedBox(height: 8),
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton.icon(
                    onPressed: _addPasted,
                    icon: const Icon(Icons.add),
                    label: const Text('Add pasted content'),
                  ),
                ),
                const SizedBox(height: 8),
                TextField(
                  controller: _bundleText,
                  minLines: 2,
                  maxLines: 5,
                  decoration: const InputDecoration(
                    labelText: 'Rules bundle JSON (optional)',
                    hintText:
                        'Empty scans with the engine seed pack. Paste a '
                        'bundle from the admin engine rules door to scan '
                        'with the server rule set, learned rules included.',
                    alignLabelWithHint: true,
                  ),
                ),
              ],
            ),
          ),
          if (_result != null) ...<Widget>[
            const SizedBox(height: 16),
            _ResultCard(result: _result!, ruleSource: _ruleSource),
          ],
        ],
      ),
    );
  }
}

class _ResultCard extends StatelessWidget {
  const _ResultCard({required this.result, required this.ruleSource});

  final PrescanResult result;
  final String ruleSource;

  @override
  Widget build(BuildContext context) {
    return AppCard(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            '${result.findings.length} findings from ${result.rulesEvaluated} '
            'rules over ${result.filesScanned} files, using $ruleSource.',
            style: const TextStyle(fontWeight: FontWeight.bold),
          ),
          if (result.refusalNotes.isNotEmpty) ...<Widget>[
            const SizedBox(height: 8),
            for (final String note in result.refusalNotes)
              Text(
                'Refused: $note',
                style: const TextStyle(color: AppColors.muted),
              ),
          ],
          const SizedBox(height: 8),
          if (result.findings.isEmpty)
            const Text(
              'The engine found nothing in this material. That is the '
              'deterministic floor only; the judging panel reads for the '
              'rest.',
            ),
          for (final PrescanFinding f in result.findings)
            ListTile(
              dense: true,
              leading: Icon(
                Icons.flag_outlined,
                color: _severityColor(f.severity),
              ),
              title: Text('${f.severity.toUpperCase()} ${f.ruleId}'),
              subtitle: Text(
                '${f.location}\n${f.title}'
                '${f.quote.isEmpty ? '' : '\n> ${f.quote}'}',
              ),
              isThreeLine: true,
            ),
        ],
      ),
    );
  }

  Color _severityColor(String severity) {
    switch (severity.toLowerCase()) {
      case 'critical':
      case 'high':
        return AppColors.danger;
      case 'medium':
        return AppColors.warn;
      default:
        return AppColors.muted;
    }
  }
}
