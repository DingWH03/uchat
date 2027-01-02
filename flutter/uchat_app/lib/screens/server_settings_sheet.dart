import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../services/settings_service.dart';
import '../widgets/app_toast.dart';

class ServerSettingsSheet extends ConsumerStatefulWidget {
  const ServerSettingsSheet({super.key});

  @override
  ConsumerState<ServerSettingsSheet> createState() => _ServerSettingsSheetState();
}

class _ServerSettingsSheetState extends ConsumerState<ServerSettingsSheet> {
  late final TextEditingController _controller;
  bool _saving = false;
  String _localeCode = 'zh';

  @override
  void initState() {
    super.initState();
    _controller = TextEditingController(text: SettingsService.defaultServerUrl);
    _load();
  }

  Future<void> _load() async {
    final settings = ref.read(settingsServiceProvider);
    final url = await settings.getServerUrl();
    final localeCode = await settings.getLocaleCode();
    _controller.text = url;
    if (mounted) {
      setState(() {
        _localeCode = localeCode == 'en' ? 'en' : 'zh';
      });
    }
  }

  String? _normalizeServerUrl(String raw) {
    var url = raw.trim();
    if (url.isEmpty) {
      AppToast.error(context, context.tr('服务器地址不能为空'));
      return null;
    }
    if (!url.contains('://')) {
      final isLocal =
          url.startsWith('localhost') ||
          url.startsWith('127.') ||
          url.startsWith('10.') ||
          url.startsWith('192.168.');
      url = '${isLocal ? 'http' : 'https'}://$url';
    }
    final uri = Uri.tryParse(url);
    if (uri == null ||
        !(uri.scheme == 'http' || uri.scheme == 'https') ||
        uri.host.isEmpty) {
      AppToast.error(context, context.tr('服务器地址格式非法'));
      return null;
    }
    while (url.endsWith('/')) {
      url = url.substring(0, url.length - 1);
    }
    return url;
  }

  Future<void> _save() async {
    final normalized = _normalizeServerUrl(_controller.text);
    if (normalized == null) return;
    setState(() => _saving = true);
    try {
      final url = normalized;
      _controller.text = url;
      await ref.read(settingsServiceProvider).setServerUrl(url);
      await ref.read(chatRepositoryProvider).resetClient(url);
      ref.invalidate(serverUrlProvider);
      if (mounted) Navigator.pop(context, url);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr(context.tr('保存失败')), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: EdgeInsets.only(
        left: 24,
        right: 24,
        top: 24,
        bottom: MediaQuery.of(context).viewInsets.bottom + 24,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            context.tr(context.tr('服务器设置')),
            style: Theme.of(context).textTheme.titleLarge,
          ),
          const SizedBox(height: 16),
          DropdownButtonFormField<String>(
            initialValue: _localeCode,
            decoration: InputDecoration(labelText: context.tr(context.tr('语言'))),
            items: [
              DropdownMenuItem(value: 'zh', child: Text(context.tr(context.tr('中文')))),
              DropdownMenuItem(value: 'en', child: Text(context.tr(context.tr('英文')))),
            ],
            onChanged: (value) async {
              if (value == null) return;
              setState(() => _localeCode = value);
              await ref.read(settingsServiceProvider).setLocaleCode(value);
              ref.read(appLocaleProvider.notifier).state = Locale(value);
            },
          ),
          const SizedBox(height: 16),
          TextField(
            controller: _controller,
            decoration: InputDecoration(
              labelText: context.tr('服务器地址'),
              hintText: 'http://127.0.0.1:25597',
              border: OutlineInputBorder(),
              prefixIcon: Icon(Icons.dns),
            ),
          ),
          const SizedBox(height: 16),
          FilledButton(
            onPressed: _saving ? null : _save,
            child: _saving
                ? const SizedBox(
                    width: 20,
                    height: 20,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : Text(context.tr(context.tr('保存'))),
          ),
        ],
      ),
    );
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }
}
