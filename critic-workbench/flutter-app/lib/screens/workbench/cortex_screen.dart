import 'package:flutter/material.dart';

import '../../api/api_client.dart';
import '../../api/token_store.dart';
import '../../cortex_graph.dart';
import '../../cortex_search.dart';
import '../../refresh/app_refresher.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/section_heading.dart';
import '../../widgets/status_chip.dart';

enum _CortexView { search, map }

class CortexScreen extends StatefulWidget {
  const CortexScreen({super.key, this.cortexApi});

  // Client supplied by the shell over its shared token store. When
  // null (standalone use), the state builds one over a fresh
  // TokenStore, which re-reads the persisted session.
  final CortexApi? cortexApi;

  @override
  State<CortexScreen> createState() => _CortexScreenState();
}

class _CortexScreenState extends State<CortexScreen> {
  final TextEditingController _queryController = TextEditingController();
  late final CortexApi _api = widget.cortexApi ?? CortexApi(TokenStore());
  List<CortexChunk> _results = const <CortexChunk>[];
  bool _searching = false;
  bool _hasSearched = false;
  _CortexView _view = _CortexView.search;
  String _submittedQuery = '';
  // The last search failed; the failure itself pops up in a box,
  // and this flag drives the standing retry card in the results
  // area.
  bool _searchFailed = false;
  bool _searchUnreachable = false;

  @override
  void dispose() {
    _queryController.dispose();
    super.dispose();
  }

  void _submit() {
    final String query = _queryController.text.trim();
    if (query.isEmpty) {
      showErrorPopup(context, 'Type what you want to find before searching.');
      return;
    }
    _runSearch(query);
  }

  void _retry() {
    if (_submittedQuery.isNotEmpty) {
      _runSearch(_submittedQuery);
    }
  }

  Future<void> _runSearch(String query) async {
    if (_searching) {
      return;
    }
    setState(() {
      _searching = true;
      _searchFailed = false;
      _searchUnreachable = false;
      _submittedQuery = query;
    });
    try {
      final List<CortexChunk> chunks = await _api.searchCortex(query);
      if (mounted) {
        setState(() {
          _results = chunks;
          _hasSearched = true;
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        setState(() {
          _results = const <CortexChunk>[];
          _hasSearched = true;
          _searchFailed = true;
          _searchUnreachable = error.statusCode == 502;
        });
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          _results = const <CortexChunk>[];
          _hasSearched = true;
          _searchFailed = true;
          _searchUnreachable = false;
        });
        showErrorPopup(context, 'Cortex search failed. Try again.');
      }
    } finally {
      if (mounted) {
        setState(() => _searching = false);
      }
    }
  }

  // The pull re-runs the last search when there is one (the query
  // in the field is left alone), then runs the app update check.
  // Before any search, the pull is just the update check.
  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(() async {
      if (_submittedQuery.isNotEmpty && !_searching) {
        await _runSearch(_submittedQuery);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    return PullRefresh(
      onRefresh: _handlePullRefresh,
      child: SingleChildScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        padding: const EdgeInsets.fromLTRB(20, 24, 20, 36),
        child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          _narrowSection(
            const SectionHeading(
              eyebrow: 'Knowledge base',
              title: 'Cortex',
              body: 'Search the knowledge that survived the gate, under your owner scope.',
            ),
          ),
          const SizedBox(height: 24),
          _narrowSection(
            AppCard(
                color: AppColors.surfaceRaised,
                padding: const EdgeInsets.all(22),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    LayoutBuilder(
                      builder: (BuildContext context, BoxConstraints constraints) {
                        final Widget field = TextField(
                          controller: _queryController,
                          textInputAction: TextInputAction.search,
                          style: const TextStyle(
                            color: AppColors.text,
                            fontSize: 16,
                          ),
                          decoration: AppInput.decoration(
                            label: 'Search Cortex',
                            hint: 'Search by topic, source, or phrase',
                            icon: Icons.search,
                          ),
                          onSubmitted: (_) => _submit(),
                        );
                        final Widget button = ElevatedButton.icon(
                          onPressed: _searching ? null : _submit,
                          icon: _searching
                              ? const SizedBox(
                                  width: 18,
                                  height: 18,
                                  child: CircularProgressIndicator(
                                    strokeWidth: 2.2,
                                  ),
                                )
                              : const Icon(Icons.search, size: 19),
                          label: Text(_searching ? 'Searching' : 'Search'),
                        );
                        if (constraints.maxWidth < 600) {
                          return Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: <Widget>[
                              field,
                              const SizedBox(height: 12),
                              button,
                            ],
                          );
                        }
                        return Row(
                          children: <Widget>[
                            Expanded(child: field),
                            const SizedBox(width: 12),
                            button,
                          ],
                        );
                      },
                    ),
                    const SizedBox(height: 18),
                    const _SearchTrustNote(),
                  ],
                ),
            ),
          ),
          const SizedBox(height: 16),
          _narrowSection(
            _CortexViewToggle(
              view: _view,
              onChanged: (_CortexView view) => setState(() => _view = view),
            ),
          ),
          const SizedBox(height: 20),
          // Text results stay in the reading column; the map takes
          // the full content width so the brain can spread out on
          // desktop instead of huddling in the column.
          if (_view == _CortexView.search)
            _narrowSection(_buildResultsArea())
          else
            _buildMapArea(),
          const SizedBox(height: 20),
          _narrowSection(const _CortexPrinciples()),
        ],
        ),
      ),
    );
  }

  // Reading-width sections (heading, search, results, principles)
  // stay in a centered 920 column on wide screens; the map
  // deliberately does not use this wrapper.
  Widget _narrowSection(Widget child) {
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 920),
        child: SizedBox(width: double.infinity, child: child),
      ),
    );
  }

  // The map draws the same submitted query as the result list. Until
  // a search has run there is no query to draw, so the map area shows
  // an honest hint instead of an invented graph.
  Widget _buildMapArea() {
    if (!_hasSearched || _submittedQuery.isEmpty) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 34),
        child: Column(
          children: <Widget>[
            const Icon(
              Icons.bubble_chart_outlined,
              color: AppColors.accent,
              size: 34,
            ),
            const SizedBox(height: 16),
            Text(
              'No map yet',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 8),
            const Text(
              'Run a search first. The map draws the same query as the result list, so until a search has run there is nothing honest to draw.',
              textAlign: TextAlign.center,
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.5,
              ),
            ),
          ],
        ),
      );
    }
    return CortexGraphView(query: _submittedQuery);
  }

  Widget _buildResultsArea() {
    if (_searching) {
      return const AppCard(
        padding: EdgeInsets.symmetric(horizontal: 24, vertical: 34),
        child: Row(
          children: <Widget>[
            SizedBox(
              width: 22,
              height: 22,
              child: CircularProgressIndicator(strokeWidth: 2.4),
            ),
            SizedBox(width: 14),
            Text(
              'Searching Cortex...',
              style: TextStyle(color: AppColors.muted, fontSize: 14),
            ),
          ],
        ),
      );
    }
    if (_searchFailed) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.all(22),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(
              _searchUnreachable
                  ? 'The workbench could not get an answer from Cortex. Nothing was searched and nothing was invented in its place.'
                  : 'The search did not complete. Nothing was searched and no results were invented in its place.',
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.55,
              ),
            ),
            const SizedBox(height: 16),
            OutlinedButton.icon(
              onPressed: _retry,
              icon: const Icon(Icons.refresh, size: 18),
              label: const Text('Retry search'),
            ),
          ],
        ),
      );
    }
    if (!_hasSearched) {
      return const SizedBox.shrink();
    }
    if (_results.isEmpty) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 34),
        child: Column(
          children: <Widget>[
            const Icon(
              Icons.search_off_outlined,
              color: AppColors.accent,
              size: 34,
            ),
            const SizedBox(height: 16),
            Text(
              'No matches in Cortex',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 8),
            Text(
              'Nothing under your owner scope matched "$_submittedQuery". Try different words, a source name, or a shorter phrase.',
              textAlign: TextAlign.center,
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.5,
              ),
            ),
          ],
        ),
      );
    }
    final int unverifiedCount =
        _results.where((CortexChunk chunk) => !chunk.isVerified).length;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          '${_results.length} ${_results.length == 1 ? 'result' : 'results'} for "$_submittedQuery"'
          '${unverifiedCount > 0 ? ' - $unverifiedCount not verified' : ''}',
          style: const TextStyle(
            color: AppColors.muted,
            fontSize: 14,
            fontWeight: FontWeight.w700,
          ),
        ),
        const SizedBox(height: 14),
        for (final CortexChunk chunk in _results) ...<Widget>[
          _ChunkCard(chunk: chunk),
          if (chunk != _results.last) const SizedBox(height: 14),
        ],
      ],
    );
  }
}

class _SearchTrustNote extends StatelessWidget {
  const _SearchTrustNote();

  @override
  Widget build(BuildContext context) {
    return const AppCard(
      color: AppColors.surface,
      padding: EdgeInsets.all(16),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Icon(Icons.info_outline, color: AppColors.accent, size: 21),
          SizedBox(width: 11),
          Expanded(
            child: Text(
              'Every result carries its trust state. Anything that has not passed verification is marked Not verified and must not be treated as fact.',
              style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.55),
            ),
          ),
        ],
      ),
    );
  }
}

class _ChunkCard extends StatelessWidget {
  const _ChunkCard({required this.chunk});

  final CortexChunk chunk;

  @override
  Widget build(BuildContext context) {
    final _TrustPresentation trust = _TrustPresentation.forTrust(chunk.trust);
    return AppCard(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              StatusChip(
                label: trust.label,
                color: trust.color,
                backgroundColor: trust.backgroundColor,
                icon: trust.icon,
              ),
              if (chunk.isAiGenerated)
                const StatusChip(
                  label: 'AI generated',
                  color: AppColors.accent2Text,
                  backgroundColor: AppColors.accent2Soft,
                  icon: Icons.smart_toy_outlined,
                ),
              if (chunk.owner.isNotEmpty)
                StatusChip(
                  label: 'Owner: ${chunk.owner}',
                  color: AppColors.muted,
                  backgroundColor: AppColors.surfaceRaised,
                  icon: Icons.person_pin_outlined,
                ),
            ],
          ),
          const SizedBox(height: 13),
          SelectableText(
            chunk.text,
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 15,
              height: 1.55,
            ),
          ),
          if (chunk.source.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            Text(
              'Source: ${chunk.source}',
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 12.5,
                height: 1.4,
              ),
            ),
          ],
          if (!chunk.isVerified) ...<Widget>[
            const SizedBox(height: 12),
            const Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Icon(
                  Icons.warning_amber_outlined,
                  color: AppColors.warn,
                  size: 17,
                ),
                SizedBox(width: 8),
                Expanded(
                  child: Text(
                    'Not verified. Do not treat this as fact.',
                    style: TextStyle(
                      color: AppColors.warn,
                      fontSize: 12.5,
                      fontWeight: FontWeight.w700,
                      height: 1.4,
                    ),
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

// How a trust state is allowed to look. Verified states get their own
// labels; unverified, AI generated unverified, and any unrecognized state
// all fall through to the same plain Not verified marker, so nothing
// unproven is ever dressed up as established knowledge.
class _TrustPresentation {
  const _TrustPresentation({
    required this.label,
    required this.color,
    required this.backgroundColor,
    required this.icon,
  });

  final String label;
  final Color color;
  final Color backgroundColor;
  final IconData icon;

  factory _TrustPresentation.forTrust(String trust) {
    switch (trust) {
      case 'proven_working':
        return const _TrustPresentation(
          label: 'Proven working',
          color: AppColors.success,
          backgroundColor: AppColors.successSoft,
          icon: Icons.verified_outlined,
        );
      case 'verified_source':
        return const _TrustPresentation(
          label: 'Verified source',
          color: AppColors.success,
          backgroundColor: AppColors.successSoft,
          icon: Icons.verified_outlined,
        );
      default:
        return const _TrustPresentation(
          label: 'Not verified',
          color: AppColors.warn,
          backgroundColor: AppColors.warnSoft,
          icon: Icons.help_outline,
        );
    }
  }
}

class _CortexPrinciples extends StatelessWidget {
  const _CortexPrinciples();

  @override
  Widget build(BuildContext context) {
    const List<_Principle> principles = <_Principle>[
      _Principle(
        icon: Icons.person_pin_outlined,
        title: 'Owner scope',
        body: 'Knowledge stays separated by record owner: what each person contributes, and what is shared.',
      ),
      _Principle(
        icon: Icons.verified_outlined,
        title: 'Trust state',
        body: 'Results must carry whether knowledge is proven, verified, or unverified.',
      ),
      _Principle(
        icon: Icons.calendar_month_outlined,
        title: 'Ingest date',
        body: 'The server clock stamps when knowledge entered, beside any source date.',
      ),
    ];
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final int columns = constraints.maxWidth >= 820 ? 3 : 1;
        final double itemWidth =
            (constraints.maxWidth - ((columns - 1) * 16)) / columns;
        return Wrap(
          spacing: 16,
          runSpacing: 16,
          children: principles
              .map(
                (_Principle principle) => SizedBox(
                  width: itemWidth,
                  child: AppCard(
                    padding: const EdgeInsets.all(20),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Icon(principle.icon, color: AppColors.accent, size: 23),
                        const SizedBox(height: 15),
                        Text(
                          principle.title,
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 7),
                        Text(
                          principle.body,
                          style: Theme.of(context).textTheme.bodyMedium,
                        ),
                      ],
                    ),
                  ),
                ),
              )
              .toList(growable: false),
        );
      },
    );
  }
}

class _Principle {
  const _Principle({
    required this.icon,
    required this.title,
    required this.body,
  });

  final IconData icon;
  final String title;
  final String body;
}

// Search | Map switch for the Cortex tab. Both views run the same
// submitted query; the toggle only changes how the answer is drawn.
class _CortexViewToggle extends StatelessWidget {
  const _CortexViewToggle({required this.view, required this.onChanged});

  final _CortexView view;
  final ValueChanged<_CortexView> onChanged;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.all(4),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
        border: Border.all(
          color: AppColors.border,
          width: AppGeometry.controlBorderWidth,
        ),
      ),
      child: Row(
        children: <Widget>[
          _segment(_CortexView.search, Icons.search, 'Search'),
          _segment(_CortexView.map, Icons.bubble_chart_outlined, 'Map'),
        ],
      ),
    );
  }

  Widget _segment(_CortexView value, IconData icon, String label) {
    final bool selected = view == value;
    return Expanded(
      child: InkWell(
        onTap: () => onChanged(value),
        borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
        child: Container(
          height: 48,
          decoration: BoxDecoration(
            color: selected ? AppColors.surfaceSoft : Colors.transparent,
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
            border: Border.all(
              color: selected ? AppColors.accent : Colors.transparent,
              width: AppGeometry.controlBorderWidth,
            ),
          ),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: <Widget>[
              Icon(
                icon,
                size: 18,
                color: selected ? AppColors.accent : AppColors.muted,
              ),
              const SizedBox(width: 8),
              Text(
                label,
                style: TextStyle(
                  color: selected ? AppColors.text : AppColors.muted,
                  fontSize: 14,
                  fontWeight: FontWeight.w700,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
