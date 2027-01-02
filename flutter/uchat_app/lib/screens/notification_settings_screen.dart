import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';

class NotificationSettingsScreen extends ConsumerStatefulWidget {
  const NotificationSettingsScreen({super.key});

  @override
  ConsumerState<NotificationSettingsScreen> createState() =>
      _NotificationSettingsScreenState();
}

class _NotificationSettingsScreenState
    extends ConsumerState<NotificationSettingsScreen> {
  bool _loading = true;
  bool _saving = false;
  bool _pushEnabled = true;
  bool _notifyPrivate = true;
  bool _notifyGroup = true;
  int? _quietStart;
  int? _quietEnd;
  int _dndHours = 0;
  final Duration _tz = DateTime.now().timeZoneOffset;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final settings = await ref
          .read(chatRepositoryProvider)
          .getNotificationSettings();
      if (!mounted) return;
      setState(() {
        _pushEnabled = settings.pushEnabled;
        _notifyPrivate = settings.notifyPrivate;
        _notifyGroup = settings.notifyGroup;
        _quietStart = settings.quietStartMinute;
        _quietEnd = settings.quietEndMinute;
        _dndHours = _hoursFromDndUntil(settings.dndUntil);
        _loading = false;
      });
    } catch (e) {
      if (mounted) {
        setState(() => _loading = false);
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
    }
  }

  int _hoursFromDndUntil(int? until) {
    if (until == null || until <= DateTime.now().millisecondsSinceEpoch) {
      return 0;
    }
    final remain = until - DateTime.now().millisecondsSinceEpoch;
    if (remain <= 3600 * 1000) return 1;
    if (remain <= 8 * 3600 * 1000) return 8;
    return 24;
  }

  String _formatMinute(int? minute) {
    if (minute == null) return context.tr('未设置');
    final h = (minute ~/ 60).toString().padLeft(2, '0');
    final m = (minute % 60).toString().padLeft(2, '0');
    return '$h:$m';
  }

  Future<void> _pickTime({required bool start}) async {
    final current = start ? _quietStart : _quietEnd;
    final initial = current ?? (start ? 22 * 60 : 7 * 60);
    final picked = await showTimePicker(
      context: context,
      initialTime: TimeOfDay(hour: initial ~/ 60, minute: initial % 60),
    );
    if (picked == null) return;
    setState(() {
      if (start) {
        _quietStart = picked.hour * 60 + picked.minute;
      } else {
        _quietEnd = picked.hour * 60 + picked.minute;
      }
    });
  }

  Future<void> _save() async {
    setState(() => _saving = true);
    try {
      final dndUntil = _dndHours == 0
          ? null
          : DateTime.now().millisecondsSinceEpoch + _dndHours * 3600 * 1000;
      final updated = await ref
          .read(chatRepositoryProvider)
          .updateNotificationSettings(
            pushEnabled: _pushEnabled,
            dndUntil: dndUntil,
            notifyPrivate: _notifyPrivate,
            notifyGroup: _notifyGroup,
            quietStartMinute: _quietStart,
            quietEndMinute: _quietEnd,
            timezoneOffsetMinutes: _tz.inMinutes,
          );
      if (!mounted) return;
      setState(() {
        _pushEnabled = updated.pushEnabled;
        _notifyPrivate = updated.notifyPrivate;
        _notifyGroup = updated.notifyGroup;
        _quietStart = updated.quietStartMinute;
        _quietEnd = updated.quietEndMinute;
        _dndHours = _hoursFromDndUntil(updated.dndUntil);
      });
      AppToast.success(context, context.tr('设置已保存'));
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(context.tr('通知设置'))),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                Card(
                  child: Column(
                    children: [
                      SwitchListTile(
                        title: Text(context.tr('推送通知')),
                        subtitle: Text(context.tr('关闭后不再接收推送消息')),
                        value: _pushEnabled,
                        onChanged: (v) => setState(() => _pushEnabled = v),
                      ),
                      const Divider(height: 1),
                      SwitchListTile(
                        title: Text(context.tr('私聊推送')),
                        value: _notifyPrivate,
                        onChanged: (v) => setState(() => _notifyPrivate = v),
                      ),
                      const Divider(height: 1),
                      SwitchListTile(
                        title: Text(context.tr('群聊推送')),
                        value: _notifyGroup,
                        onChanged: (v) => setState(() => _notifyGroup = v),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 16),
                Text(
                  context.tr('静默时段'),
                  style: Theme.of(context).textTheme.titleSmall,
                ),
                const SizedBox(height: 8),
                Card(
                  child: Column(
                    children: [
                      ListTile(
                        leading: const Icon(Icons.bedtime_outlined),
                        title: Text(context.tr('静默时段开始')),
                        trailing: Text(_formatMinute(_quietStart)),
                        onTap: () => _pickTime(start: true),
                      ),
                      const Divider(height: 1),
                      ListTile(
                        leading: const Icon(Icons.wb_sunny_outlined),
                        title: Text(context.tr('静默时段结束')),
                        trailing: Text(_formatMinute(_quietEnd)),
                        onTap: () => _pickTime(start: false),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 16),
                DropdownButtonFormField<int>(
                  initialValue: _dndHours,
                  decoration: InputDecoration(
                    labelText: context.tr('免打扰'),
                    prefixIcon: const Icon(Icons.do_not_disturb_on_outlined),
                  ),
                  items: [
                    DropdownMenuItem(value: 0, child: Text(context.tr('关闭'))),
                    DropdownMenuItem(value: 1, child: Text(context.tr('1小时'))),
                    DropdownMenuItem(value: 8, child: Text(context.tr('8小时'))),
                    DropdownMenuItem(
                      value: 24,
                      child: Text(context.tr('24小时')),
                    ),
                  ],
                  onChanged: (v) => setState(() => _dndHours = v ?? 0),
                ),
                const SizedBox(height: 24),
                FilledButton(
                  onPressed: _saving ? null : _save,
                  child: _saving
                      ? const SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : Text(context.tr('保存设置')),
                ),
              ],
            ),
    );
  }
}
