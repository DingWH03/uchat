import 'package:file_selector/file_selector.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/app_strings.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../providers/app_providers.dart';
import '../widgets/app_toast.dart';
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
