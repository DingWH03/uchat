import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
import '../models/social_models.dart';
import '../widgets/avatar_widget.dart';
import 'login_screen.dart';

class ProfileTab extends ConsumerStatefulWidget {
  const ProfileTab({super.key});

  @override
  ConsumerState<ProfileTab> createState() => _ProfileTabState();
}

class _ProfileTabState extends ConsumerState<ProfileTab> {
  String? _avatarPath;

  @override
  void initState() {
    super.initState();
    _loadAvatar();
  }

  Future<void> _loadAvatar() async {
    final state = await ref.read(chatRepositoryProvider).getStateSnapshot();
    if (state.userId != null) {
      final path = await ref
          .read(chatRepositoryProvider)
          .getLocalAvatarPath(state.userId!);
      if (mounted) setState(() => _avatarPath = path);
    }
  }

  Future<void> _editUsername(String current) async {
    final controller = TextEditingController(text: current);
    final result = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('修改用户名')),
        content: TextField(
          controller: controller,
          decoration: const InputDecoration(border: OutlineInputBorder()),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, controller.text),
            child: Text(context.tr('保存')),
          ),
        ],
      ),
    );
    if (result != null && result.isNotEmpty) {
      try {
        await ref.read(chatRepositoryProvider).updateProfile(result.trim());
        ref.invalidate(clientStateProvider);
        if (mounted) {
          AppToast.success(context, context.tr('用户名已更新'));
        }
      } catch (e) {
        if (mounted) {
          AppToast.error(context, context.tr('修改失败'), detail: e.toString());
        }
      }
    }
  }

  Future<void> _uploadAvatar() async {
    final file = await openFile(
      acceptedTypeGroups: const [
        XTypeGroup(
          label: 'Images',
          extensions: ['png', 'jpg', 'jpeg', 'webp'],
          mimeTypes: ['image/png', 'image/jpeg', 'image/webp'],
        ),
      ],
    );
    if (file == null) return;
    try {
      final repo = ref.read(chatRepositoryProvider);
      final bytes = await file.readAsBytes();
      await repo.uploadAvatar(file.name, bytes);
      await _loadAvatar();
      ref.invalidate(clientStateProvider);
      if (mounted) {
        AppToast.success(context, context.tr('头像已更新'));
      }
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('上传头像失败'), detail: e.toString());
      }
    }
  }

  Future<void> _changePassword(int userId) async {
    final oldController = TextEditingController();
    final newController = TextEditingController();
    await showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(context.tr('修改密码')),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              controller: oldController,
              obscureText: true,
              decoration: InputDecoration(labelText: context.tr('旧密码')),
            ),
            TextField(
              controller: newController,
              obscureText: true,
              decoration: InputDecoration(labelText: context.tr('新密码')),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(context.tr('取消')),
          ),
          FilledButton(
            onPressed: () async {
              try {
                await ref
                    .read(chatRepositoryProvider)
                    .changePassword(
                      userId: userId,
                      oldPassword: oldController.text,
                      newPassword: newController.text,
                    );
                if (context.mounted) {
                  Navigator.pop(context);
                  AppToast.success(context, context.tr('密码已修改'));
                }
              } catch (e) {
                if (context.mounted) {
                  AppToast.error(
                    context,
                    context.tr('修改失败'),
                    detail: e.toString(),
                  );
                }
              }
            },
            child: Text(context.tr('确定')),
          ),
        ],
      ),
    );
  }

  Future<void> _showDiagnostics() async {
    final log = ref.read(logServiceProvider);
    final path = log.logPath();
    final tail = log.logTail();
    if (!mounted) return;
    await showDialog<void>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(dialogContext.tr('诊断日志')),
        content: SizedBox(
          width: 640,
          height: 420,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SelectableText(
                path ?? dialogContext.tr('日志文件尚未生成'),
                style: Theme.of(dialogContext).textTheme.bodySmall,
              ),
              const SizedBox(height: 8),
              Expanded(
                child: Container(
                  padding: const EdgeInsets.all(8),
                  decoration: BoxDecoration(
                    color: Theme.of(
                      dialogContext,
                    ).colorScheme.surfaceContainerHighest,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: SingleChildScrollView(
                    child: SelectableText(
                      tail?.isNotEmpty == true
                          ? tail!
                          : dialogContext.tr('暂无日志'),
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 12,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialogContext),
            child: Text(dialogContext.tr('关闭')),
          ),
        ],
      ),
    );
  }

  Future<void> _showDevices() async {
    final repo = ref.read(chatRepositoryProvider);
    List<UserSessionItem> sessions;
    try {
      sessions = await repo.listSessions();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
      return;
    }
    if (!mounted) return;
    await showDialog<void>(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) {
          Future<void> reload() async {
            try {
              final fresh = await repo.listSessions();
              setDialogState(() => sessions = fresh);
            } catch (_) {}
          }

          return AlertDialog(
            title: Text(context.tr('设备管理')),
            content: SizedBox(
              width: 440,
              height: 380,
              child: sessions.isEmpty
                  ? Center(child: Text(context.tr('暂无数据')))
                  : ListView.builder(
                      itemCount: sessions.length,
                      itemBuilder: (context, index) {
                        final s = sessions[index];
                        final time = DateTime.fromMillisecondsSinceEpoch(
                          s.createdAt,
                        ).toString();
                        return ListTile(
                          dense: true,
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
                              ? null
                              : IconButton(
                                  tooltip: context.tr('下线'),
                                  icon: const Icon(Icons.logout),
                                  onPressed: () async {
                                    try {
                                      await repo.revokeSession(s.sessionKey);
                                      await reload();
                                    } catch (e) {
                                      if (context.mounted) {
                                        AppToast.error(
                                          context,
                                          context.tr('操作失败'),
                                          detail: e.toString(),
                                        );
                                      }
                                    }
                                  },
                                ),
                        );
                      },
                    ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(dialogContext),
                child: Text(context.tr('关闭')),
              ),
            ],
          );
        },
      ),
    );
  }

  Future<void> _showNotificationSettings() async {
    final repo = ref.read(chatRepositoryProvider);
    NotificationSettingsItem settings;
    try {
      settings = await repo.getNotificationSettings();
    } catch (e) {
      if (mounted) {
        AppToast.error(context, context.tr('加载失败'), detail: e.toString());
      }
      return;
    }
    if (!mounted) return;
    var pushEnabled = settings.pushEnabled;
    var notifyPrivate = settings.notifyPrivate;
    var notifyGroup = settings.notifyGroup;
    int? quietStart = settings.quietStartMinute;
    int? quietEnd = settings.quietEndMinute;
    final timezoneOffset = DateTime.now().timeZoneOffset.inMinutes;
    var dndHours = 0;
    final until = settings.dndUntil;
    if (until != null && until > DateTime.now().millisecondsSinceEpoch) {
      final remain = until - DateTime.now().millisecondsSinceEpoch;
      if (remain <= 3600 * 1000) {
        dndHours = 1;
      } else if (remain <= 8 * 3600 * 1000) {
        dndHours = 8;
      } else {
        dndHours = 24;
      }
    }
    await showDialog<void>(
      context: context,
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, setDialogState) => AlertDialog(
          title: Text(context.tr('通知设置')),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(context.tr('推送通知')),
                value: pushEnabled,
                onChanged: (v) => setDialogState(() => pushEnabled = v),
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(context.tr('私聊推送')),
                value: notifyPrivate,
                onChanged: (v) => setDialogState(() => notifyPrivate = v),
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(context.tr('群聊推送')),
                value: notifyGroup,
                onChanged: (v) => setDialogState(() => notifyGroup = v),
              ),
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(context.tr('静默时段开始')),
                trailing: Text(
                  quietStart == null
                      ? context.tr('未设置')
                      : '${(quietStart! ~/ 60).toString().padLeft(2, '0')}:${(quietStart! % 60).toString().padLeft(2, '0')}',
                ),
                onTap: () async {
                  final picked = await showTimePicker(
                    context: context,
                    initialTime: TimeOfDay(
                      hour: (quietStart ?? 1320) ~/ 60,
                      minute: (quietStart ?? 1320) % 60,
                    ),
                  );
                  if (picked != null) {
                    setDialogState(
                      () => quietStart = picked.hour * 60 + picked.minute,
                    );
                  }
                },
              ),
              ListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(context.tr('静默时段结束')),
                trailing: Text(
                  quietEnd == null
                      ? context.tr('未设置')
                      : '${(quietEnd! ~/ 60).toString().padLeft(2, '0')}:${(quietEnd! % 60).toString().padLeft(2, '0')}',
                ),
                onTap: () async {
                  final picked = await showTimePicker(
                    context: context,
                    initialTime: TimeOfDay(
                      hour: (quietEnd ?? 420) ~/ 60,
                      minute: (quietEnd ?? 420) % 60,
                    ),
                  );
                  if (picked != null) {
                    setDialogState(
                      () => quietEnd = picked.hour * 60 + picked.minute,
                    );
                  }
                },
              ),
              DropdownButtonFormField<int>(
                initialValue: dndHours,
                decoration: InputDecoration(
                  labelText: context.tr('免打扰'),
                  border: const OutlineInputBorder(),
                ),
                items: [
                  DropdownMenuItem(value: 0, child: Text(context.tr('关闭'))),
                  DropdownMenuItem(value: 1, child: Text(context.tr('1小时'))),
                  DropdownMenuItem(value: 8, child: Text(context.tr('8小时'))),
                  DropdownMenuItem(value: 24, child: Text(context.tr('24小时'))),
                ],
                onChanged: (v) => setDialogState(() => dndHours = v ?? 0),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(dialogContext),
              child: Text(context.tr('取消')),
            ),
            FilledButton(
              onPressed: () async {
                final dndUntil = dndHours == 0
                    ? null
                    : DateTime.now().millisecondsSinceEpoch +
                          dndHours * 3600 * 1000;
                try {
                  await repo.updateNotificationSettings(
                    pushEnabled: pushEnabled,
                    dndUntil: dndUntil,
                    notifyPrivate: notifyPrivate,
                    notifyGroup: notifyGroup,
                    quietStartMinute: quietStart,
                    quietEndMinute: quietEnd,
                    timezoneOffsetMinutes: timezoneOffset,
                  );
                  if (dialogContext.mounted) {
                    Navigator.pop(dialogContext);
                    AppToast.success(context, context.tr('设置已保存'));
                  }
                } catch (e) {
                  if (dialogContext.mounted) {
                    AppToast.error(
                      context,
                      context.tr('操作失败'),
                      detail: e.toString(),
                    );
                  }
                }
              },
              child: Text(context.tr('保存设置')),
            ),
          ],
        ),
      ),
    );
  }

  Future<void> _logout() async {
    await ref.read(pushServiceProvider).onLoggedOut();
    await ref.read(chatRepositoryProvider).logout();
    if (mounted) {
      Navigator.of(context).pushAndRemoveUntil(
        MaterialPageRoute(builder: (_) => const LoginScreen()),
        (_) => false,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final stateAsync = ref.watch(clientStateProvider);

    return Scaffold(
      appBar: AppBar(title: Text(context.tr('我的'))),
      body: stateAsync.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (e, _) => Center(child: Text('$e')),
        data: (state) {
          final username = state.username ?? context.tr('用户');
          return ListView(
            padding: const EdgeInsets.all(24),
            children: [
              Center(
                child: AvatarWidget(
                  localPath: _avatarPath,
                  label: username,
                  radius: 48,
                ),
              ),
              const SizedBox(height: 16),
              Center(
                child: Text(
                  username,
                  style: Theme.of(context).textTheme.headlineSmall,
                ),
              ),
              if (state.userId != null)
                Center(
                  child: Text(
                    'ID: ${state.userId}',
                    style: Theme.of(context).textTheme.bodyMedium,
                  ),
                ),
              const SizedBox(height: 32),
              ListTile(
                leading: const Icon(Icons.photo_camera),
                title: Text(context.tr('更换头像')),
                onTap: _uploadAvatar,
              ),
              ListTile(
                leading: const Icon(Icons.edit),
                title: Text(context.tr('修改用户名')),
                onTap: () => _editUsername(username),
              ),
              if (state.userId != null)
                ListTile(
                  leading: const Icon(Icons.lock),
                  title: Text(context.tr('修改密码')),
                  onTap: () => _changePassword(state.userId!),
                ),
              ListTile(
                leading: const Icon(Icons.devices),
                title: Text(context.tr('设备管理')),
                onTap: _showDevices,
              ),
              ListTile(
                leading: const Icon(Icons.notifications_active_outlined),
                title: Text(context.tr('通知设置')),
                onTap: _showNotificationSettings,
              ),
              ListTile(
                leading: const Icon(Icons.bug_report_outlined),
                title: Text(context.tr('诊断日志')),
                onTap: _showDiagnostics,
              ),
              ListTile(
                leading: Icon(
                  Icons.logout,
                  color: Theme.of(context).colorScheme.error,
                ),
                title: Text(
                  context.tr('退出登录'),
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
                onTap: _logout,
              ),
            ],
          );
        },
      ),
    );
  }
}
