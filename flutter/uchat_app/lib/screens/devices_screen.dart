import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../l10n/app_strings.dart';
import '../models/social_models.dart';
import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';

class DevicesScreen extends ConsumerStatefulWidget {
  const DevicesScreen({super.key});

  @override
  ConsumerState<DevicesScreen> createState() => _DevicesScreenState();
}

class _DevicesScreenState extends ConsumerState<DevicesScreen> {
  List<UserSessionItem> _sessions = [];
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _loading = true);
    try {
      final sessions = await ref.read(chatRepositoryProvider).listSessions();
      if (mounted) setState(() => _sessions = sessions);
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
    } finally {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _revoke(UserSessionItem session) async {
    try {
      await ref.read(chatRepositoryProvider).revokeSession(session.sessionKey);
      await _load();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('操作失败'), detail: e.toString());
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text(context.tr('设备管理')),
        actions: [
          IconButton(
            tooltip: context.tr('刷新'),
            onPressed: _load,
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: _loading && _sessions.isEmpty
          ? const Center(child: CircularProgressIndicator())
          : RefreshIndicator(
              onRefresh: _load,
              child: _sessions.isEmpty
                  ? ListView(
                      children: [
                        const SizedBox(height: 120),
                        Center(child: Text(context.tr('暂无设备'))),
                      ],
                    )
                  : ListView.separated(
                      padding: const EdgeInsets.symmetric(vertical: 8),
                      itemCount: _sessions.length,
                      separatorBuilder: (_, _) => const Divider(height: 1),
                      itemBuilder: (context, index) {
                        final s = _sessions[index];
                        final time = DateFormat('yyyy-MM-dd HH:mm').format(
                          DateTime.fromMillisecondsSinceEpoch(s.createdAt),
                        );
                        return ListTile(
                          leading: Icon(
                            s.current
                                ? Icons.devices
                                : Icons.phone_android_outlined,
                          ),
                          title: Text(
                            s.device?.isNotEmpty == true
                                ? s.device!
                                : 'ID ${s.sessionKey}',
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                          ),
                          subtitle: Text(
                            '${s.current ? context.tr('当前设备') : ''} '
                            '${s.ip ?? ''} · $time',
                          ),
                          trailing: s.current
                              ? Chip(
                                  label: Text(context.tr('当前设备')),
                                  visualDensity: VisualDensity.compact,
                                )
                              : IconButton(
                                  tooltip: context.tr('下线'),
                                  icon: const Icon(Icons.logout),
                                  onPressed: () => _revoke(s),
                                ),
                        );
                      },
                    ),
            ),
    );
  }
}
