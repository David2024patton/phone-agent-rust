// Model provider settings for one account, behind GET and PUT
// /api/me/provider. This lives in its own library, apart from the
// dashboard screen that renders it, for two reasons: the screen
// file pulls in the web-only upload picker, which a VM test can
// never load, and the contract here (response keys, the save body's
// key rules, the row subtitle wording) deserves tests that run
// against the real code.
//
// The stored API key itself is never returned by the server;
// keySet only says whether one is saved, exactly like the GitHub
// token and MiMo key status lines on the dashboard.
class ProviderSettings {
  const ProviderSettings({
    required this.provider,
    required this.baseUrl,
    required this.model,
    required this.sequential,
    required this.keySet,
  });

  final String provider;
  final String baseUrl;
  final String model;
  final bool sequential;
  final bool keySet;

  factory ProviderSettings.fromJson(Map<String, dynamic> json) {
    final String provider =
        _stringValue(json, 'provider', fallbacks: <String>['kind']);
    return ProviderSettings(
      provider: provider.isEmpty ? 'server' : provider,
      baseUrl: _stringValue(json, 'base_url', fallbacks: <String>['baseUrl']),
      model: _stringValue(json, 'model'),
      sequential: _boolValue(json, 'sequential'),
      keySet: _boolValue(
        json,
        'key_set',
        fallbacks: <String>['keySet', 'has_key', 'set'],
      ),
    );
  }
}

// One save to PUT /api/me/provider. The key is tri-state on
// purpose: a null or empty apiKey leaves the stored key untouched,
// and clearKey asks the server to drop it. The workbench save path
// never sends both at once.
class ProviderSettingsUpdate {
  const ProviderSettingsUpdate({
    required this.provider,
    required this.baseUrl,
    required this.model,
    required this.sequential,
    this.apiKey,
    this.clearKey = false,
  });

  final String provider;
  final String baseUrl;
  final String model;
  final bool sequential;
  final String? apiKey;
  final bool clearKey;

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'provider': provider,
      'base_url': baseUrl,
      'model': model,
      'sequential': sequential,
      if (apiKey != null && apiKey!.isNotEmpty) 'api_key': apiKey,
      if (clearKey) 'clear_key': true,
    };
  }
}

// The provider choices the picker offers: the OpenCode and
// models.dev catalog, in plain words. The value is what the API
// stores; the note is the one line shown under the picker for the
// choice currently picked, and it says which key or address the
// user must supply.
const List<({String value, String label, String note})> kProviderChoices =
    <({String value, String label, String note})>[
  (
    value: 'server',
    label: 'Server default',
    note: 'Use the model and key this server already has set up.',
  ),
  (
    value: 'mimo',
    label: 'MiMo (Xiaomi)',
    note: 'Run the critics on Xiaomi MiMo with your own MiMo key.',
  ),
  (
    value: 'openai',
    label: 'OpenAI',
    note: 'Run the critics on OpenAI with your own OpenAI key.',
  ),
  (
    value: 'anthropic',
    label: 'Anthropic',
    note: 'Run the critics on Claude with your own Anthropic key.',
  ),
  (
    value: 'google',
    label: 'Google Gemini',
    note:
        'Run the critics on Google Gemini with your own Google AI API key.',
  ),
  (
    value: 'openrouter',
    label: 'OpenRouter',
    note: 'One OpenRouter key reaches models from many makers.',
  ),
  (
    value: 'xai',
    label: 'xAI Grok',
    note: 'Run the critics on xAI Grok with your own xAI key.',
  ),
  (
    value: 'deepseek',
    label: 'DeepSeek',
    note: 'Run the critics on DeepSeek with your own DeepSeek key.',
  ),
  (
    value: 'mistral',
    label: 'Mistral',
    note: 'Run the critics on Mistral with your own Mistral key.',
  ),
  (
    value: 'groq',
    label: 'Groq',
    note:
        'Run the critics on Groq with your own Groq key. Groq runs open models fast.',
  ),
  (
    value: 'together',
    label: 'Together AI',
    note: 'Run the critics on Together AI with your own Together key.',
  ),
  (
    value: 'fireworks',
    label: 'Fireworks AI',
    note: 'Run the critics on Fireworks AI with your own Fireworks key.',
  ),
  (
    value: 'perplexity',
    label: 'Perplexity',
    note: 'Run the critics on Perplexity with your own Perplexity key.',
  ),
  (
    value: 'cerebras',
    label: 'Cerebras',
    note:
        'Run the critics on Cerebras with your own Cerebras key. Cerebras runs open models fast.',
  ),
  (
    value: 'sambanova',
    label: 'SambaNova',
    note: 'Run the critics on SambaNova with your own SambaNova key.',
  ),
  (
    value: 'cohere',
    label: 'Cohere',
    note: 'Run the critics on Cohere with your own Cohere key.',
  ),
  (
    value: 'azure',
    label: 'Azure OpenAI',
    note:
        'Your Azure resource address goes in Base URL; the model is your deployment name.',
  ),
  (
    value: 'amazon-bedrock',
    label: 'Amazon Bedrock',
    note:
        'The key field takes access key, secret, and region joined with | characters.',
  ),
  (
    value: 'github-copilot',
    label: 'GitHub Copilot',
    note:
        'Run the critics through GitHub Copilot. The key is your Copilot access token.',
  ),
  (
    value: 'vercel',
    label: 'Vercel AI Gateway',
    note:
        'Run the critics through the Vercel AI Gateway with your own Vercel key.',
  ),
  (
    value: 'opencode',
    label: 'OpenCode Zen / Go',
    note:
        'Run the critics through OpenCode Zen or Go with your own OpenCode key.',
  ),
  (
    value: 'venice',
    label: 'Venice AI',
    note: 'Run the critics on Venice AI with your own Venice key.',
  ),
  (
    value: '302ai',
    label: '302.AI',
    note: 'Run the critics through 302.AI with your own 302.AI key.',
  ),
  (
    value: 'cloudflare-workers-ai',
    label: 'Cloudflare Workers AI',
    note:
        'Paste your full Cloudflare gateway address in Base URL. The key is your Cloudflare API token.',
  ),
  (
    value: 'cloudflare-ai-gateway',
    label: 'Cloudflare AI Gateway',
    note: 'Paste your full Cloudflare gateway address in Base URL.',
  ),
  (
    value: 'gitlab',
    label: 'GitLab Duo',
    note: 'Run the critics through GitLab Duo with your own GitLab token.',
  ),
  (
    value: 'opencode-go',
    label: 'OpenCode Go',
    note: "OpenCode's \$10 subscription. Use your OpenCode Go subscription key.",
  ),
  (
    value: 'kilo',
    label: 'Kilo AI',
    note: 'Run the critics through Kilo AI with your own Kilo key.',
  ),
  (
    value: 'deepinfra',
    label: 'DeepInfra',
    note: 'Run the critics on DeepInfra with your own DeepInfra key.',
  ),
  (
    value: 'nebius',
    label: 'Nebius AI Studio',
    note: 'Run the critics on Nebius AI Studio with your own Nebius key.',
  ),
  (
    value: 'hyperbolic',
    label: 'Hyperbolic',
    note: 'Run the critics on Hyperbolic with your own Hyperbolic key.',
  ),
  (
    value: 'moonshotai',
    label: 'Moonshot AI (Kimi)',
    note: 'Run the critics on Moonshot AI (Kimi) with your own Moonshot key.',
  ),
  (
    value: 'novita',
    label: 'Novita AI',
    note: 'Run the critics on Novita AI with your own Novita key.',
  ),
  (
    value: 'siliconflow',
    label: 'SiliconFlow',
    note: 'Run the critics on SiliconFlow with your own SiliconFlow key.',
  ),
  (
    value: 'zai',
    label: 'Z.AI (GLM)',
    note: 'Run the critics on Z.AI (GLM) with your own Z.AI key.',
  ),
  (
    value: 'featherless',
    label: 'Featherless AI',
    note: 'Run the critics on Featherless AI with your own Featherless key.',
  ),
  (
    value: 'nscale',
    label: 'Nscale',
    note: 'Run the critics on Nscale with your own Nscale key.',
  ),
  (
    value: 'voyage',
    label: 'Voyage AI',
    note:
        'Voyage AI is embeddings and rerank only, with no chat, so critics cannot run on it yet.',
  ),
  (
    value: 'jina',
    label: 'Jina AI',
    note:
        'Run the critics on Jina AI with your own Jina key. Chat works only for its jina-vlm model.',
  ),
  (
    value: 'local',
    label: 'Local model',
    note:
        'A model on your own machine or network. No key needed if it does not ask for one.',
  ),
  (
    value: 'ollama',
    label: 'Ollama Cloud',
    note: "Ollama's hosted models with your Ollama key.",
  ),
];

// The base address a provider rides when the user leaves Base
// URL blank, for the providers that have one fixed address.
// Providers whose address belongs to the user (Azure, Bedrock,
// the Cloudflare entries, a local model) are absent: an
// empty result means there is no catalog default to name.
const Map<String, String> kProviderDefaultBaseUrls = <String, String>{
  'mimo': 'https://api.xiaomimimo.com/v1',
  'openai': 'https://api.openai.com/v1',
  'anthropic': 'https://api.anthropic.com',
  'google': 'https://generativelanguage.googleapis.com/v1beta',
  'openrouter': 'https://openrouter.ai/api/v1',
  'xai': 'https://api.x.ai/v1',
  'deepseek': 'https://api.deepseek.com/v1',
  'mistral': 'https://api.mistral.ai/v1',
  'groq': 'https://api.groq.com/openai/v1',
  'together': 'https://api.together.xyz/v1',
  'fireworks': 'https://api.fireworks.ai/inference/v1',
  'perplexity': 'https://api.perplexity.ai',
  'cerebras': 'https://api.cerebras.ai/v1',
  'sambanova': 'https://api.sambanova.ai/v1',
  'cohere': 'https://api.cohere.ai/compatibility/v1',
  'github-copilot': 'https://api.githubcopilot.com',
  'vercel': 'https://ai-gateway.vercel.sh/v1',
  'opencode': 'https://opencode.ai/zen/v1',
  'venice': 'https://api.venice.ai/api/v1',
  '302ai': 'https://api.302.ai/v1',
  'gitlab': 'https://cloud.gitlab.com/ai/v1/proxy/openai/v1',
  'opencode-go': 'https://opencode.ai/zen/go/v1',
  'kilo': 'https://ai-gateway.kilo.ai/api/v1',
  'deepinfra': 'https://api.deepinfra.com/v1/openai',
  'nebius': 'https://api.studio.nebius.ai/v1',
  'hyperbolic': 'https://api.hyperbolic.xyz/v1',
  'moonshotai': 'https://api.moonshot.ai/v1',
  'novita': 'https://api.novita.ai/v3/openai',
  'siliconflow': 'https://api.siliconflow.cn/v1',
  'zai': 'https://api.z.ai/api/paas/v4',
  'featherless': 'https://api.featherless.ai/v1',
  'nscale': 'https://inference.api.nscale.com/v1',
  'voyage': 'https://api.voyageai.com/v1',
  'jina': 'https://api.jina.ai/v1',
  'ollama': 'https://ollama.com/v1',
};

// The catalog default base address for a provider, or the empty
// string when the provider has none and the user supplies it.
String providerDefaultBaseUrl(String value) {
  return kProviderDefaultBaseUrls[value] ?? '';
}

// The short name used in sentences about the current state: the
// picker label with any bracketed extra dropped, so the MiMo
// chip reads 'MiMo (Xiaomi)' in the picker and plain 'MiMo' in a
// subtitle. A value outside the catalog reads as the default.
String providerDisplayName(String value) {
  for (final ({String value, String label, String note}) choice
      in kProviderChoices) {
    if (choice.value == value) {
      final String label = choice.label;
      final int paren = label.indexOf(' (');
      return paren < 0 ? label : label.substring(0, paren);
    }
  }
  return 'Server default';
}

String providerChoiceNote(String value) {
  for (final ({String value, String label, String note}) choice
      in kProviderChoices) {
    if (choice.value == value) {
      return choice.note;
    }
  }
  return '';
}

// The settings row's subtitle, in plain words: which provider the
// account rides, and whether its critics run one at a time or
// together. Null settings mean the state has not loaded yet.
String providerRowSubtitle(ProviderSettings? settings) {
  if (settings == null) {
    return 'Checking your saved choice';
  }
  if (settings.provider == 'server') {
    return 'Server default';
  }
  final String pace = settings.sequential ? 'one at a time' : 'together';
  return '${providerDisplayName(settings.provider)}, $pace';
}

// Tolerant field readers, mirroring the dashboard client's
// parsers: the contract keys win, fallback spellings are accepted,
// and anything missing reads as the empty or false value.
String _stringValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is String && value.isNotEmpty) {
      return value;
    }
  }
  return '';
}

bool _boolValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is bool) {
      return value;
    }
  }
  return false;
}
