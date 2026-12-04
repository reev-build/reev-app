import '../state/settings_state.dart';

/// Ship-time provider template catalog for the add-provider picker
/// (reference: ProviderTemplatePicker fed by providerTemplates from the
/// built-in release; REEV has no remote release yet, so the catalog ships
/// as data here and the app can override it with
/// SettingsController.providerTemplates).
///
/// This file is data, not layout: widgets must render from this list and
/// never hard-code a provider name. Endpoint URLs are the providers'
/// documented API bases; the `official` flag mirrors the reference's
/// OFFICIAL_PROVIDER_TEMPLATE_IDS group (z.ai / BigModel first).
const providerTemplateCatalog = <ProviderTemplateItem>[
  ProviderTemplateItem(
    id: 'zai-standard-api',
    name: 'Z.ai',
    baseUrl: 'https://api.z.ai/api/paas/v4',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://z.ai/manage-apikey/apikey-list',
    official: true,
  ),
  ProviderTemplateItem(
    id: 'bigmodel-standard-api',
    name: 'BigModel',
    baseUrl: 'https://open.bigmodel.cn/api/paas/v4',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://open.bigmodel.cn/usercenter/apikeys',
    official: true,
  ),
  ProviderTemplateItem(
    id: 'openai',
    name: 'OpenAI',
    baseUrl: 'https://api.openai.com/v1',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://platform.openai.com/api-keys',
  ),
  ProviderTemplateItem(
    id: 'anthropic',
    name: 'Anthropic',
    baseUrl: 'https://api.anthropic.com',
    apiFormat: 'anthropic-messages',
    apiKeyUrl: 'https://console.anthropic.com/settings/keys',
  ),
  ProviderTemplateItem(
    id: 'gemini',
    name: 'Google Gemini',
    baseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://aistudio.google.com/apikey',
  ),
  ProviderTemplateItem(
    id: 'google-ai-studio-liveapi',
    name: 'Google Gemini Live',
    // The engine builds the WebSocket path from the host: no path here.
    baseUrl: 'https://generativelanguage.googleapis.com',
    apiFormat: 'google-liveapi',
    apiKeyUrl: 'https://aistudio.google.com/apikey',
  ),
  ProviderTemplateItem(
    id: 'openrouter',
    name: 'OpenRouter',
    baseUrl: 'https://openrouter.ai/api/v1',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://openrouter.ai/keys',
  ),
  ProviderTemplateItem(
    id: 'deepseek',
    name: 'DeepSeek',
    baseUrl: 'https://api.deepseek.com',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://platform.deepseek.com/api_keys',
  ),
  ProviderTemplateItem(
    id: 'mistral',
    name: 'Mistral',
    baseUrl: 'https://api.mistral.ai/v1',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://console.mistral.ai/api-keys',
  ),
  ProviderTemplateItem(
    id: 'xai',
    name: 'xAI',
    baseUrl: 'https://api.x.ai/v1',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://console.x.ai/',
  ),
  ProviderTemplateItem(
    id: 'groq',
    name: 'Groq',
    baseUrl: 'https://api.groq.com/openai/v1',
    apiFormat: 'openai-chat-completions',
    apiKeyUrl: 'https://console.groq.com/keys',
  ),
];
